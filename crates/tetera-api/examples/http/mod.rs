//! What the examples that talk to a server over HTTP share.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::extensions::PACKAGES;
use tetera_api::instrument::Instrument;
use tetera_api::server::{Options, Roots, build_from};

/// An example's result.
pub type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

/// A server on `root`'s roots, on a loopback port the system picks.
pub struct Server {
    /// Where it listens.
    pub addr: SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<tetera_core::Result<()>>,
}

impl Server {
    /// Starts one.
    pub fn start(
        runtime: &tokio::runtime::Runtime,
        instrument: &Arc<Instrument>,
        root: &Path,
    ) -> Fallible<Self> {
        let service = build_from(
            instrument.clone(),
            Roots::make(root.join("data"), root.join("scratch"))?,
            Options::default(),
        )?;
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
        let addr = listener.local_addr()?;
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let serving = runtime.spawn(service.serve(listener, async {
            let _ = stopped.await;
        }));
        Ok(Self {
            addr,
            stop,
            serving,
        })
    }

    /// Stops it, and waits for it.
    pub fn stop(self, runtime: &tokio::runtime::Runtime) -> Fallible<()> {
        let _ = self.stop.send(());
        runtime.block_on(self.serving)??;
        Ok(())
    }
}

/// `page` at `/` on a port the system picks, and anything else passed on to the service at
/// `service` (P3.03a′; shared since P3.07b′): a page that reads the service with `fetch` must be
/// of its origin. Each connection answers one request, then closes.
pub fn serve_page(service: SocketAddr, page: &'static str) -> Fallible<SocketAddr> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                if let Err(e) = pass_on(stream, service, page) {
                    eprintln!("the page's server: {e}");
                }
            });
        }
    });
    Ok(addr)
}

/// Answers `stream`'s request: `page`, or the service's answer to its `GET`.
fn pass_on(mut stream: std::net::TcpStream, service: SocketAddr, page: &str) -> Fallible<()> {
    let mut head = Vec::new();
    let mut byte = [0u8];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte)? == 1 {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head);
    let path = head.split(' ').nth(1).unwrap_or("/");
    if path == "/" || path.starts_with("/?") {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
            page.len()
        )?;
        return Ok(());
    }
    let mut upstream = std::net::TcpStream::connect(service)?;
    write!(
        upstream,
        "GET {path} HTTP/1.1\r\nHost: {service}\r\nConnection: close\r\n\r\n"
    )?;
    std::io::copy(&mut upstream, &mut stream)?;
    Ok(())
}

/// The first JPEG of the MJPEG stream at `path`.
pub fn mjpeg_frame(addr: SocketAddr, path: &str) -> Fallible<Vec<u8>> {
    let mut s = std::net::TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: {addr}\r\n\r\n")?;
    let mut got = Vec::new();
    let mut buffer = [0_u8; 1 << 16];
    loop {
        let n = match s.read(&mut buffer) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{path}: {e}").into()),
        };
        if n == 0 {
            return Err(format!("{path}: the stream ended before a frame").into());
        }
        got.extend_from_slice(&buffer[..n]);
        let text = String::from_utf8_lossy(&got);
        if let Some(at) = text.find("Content-Length: ")
            && let Some(end) = text[at..].find("\r\n\r\n")
        {
            let length: usize = text[at + 16..at + end].trim().parse()?;
            let start = at + end + 4;
            if got.len() >= start + length {
                return Ok(got[start..start + length].to_vec());
            }
        }
    }
}

/// The JPEGs a second of the MJPEG stream at `path`, over `time` from its first.
pub fn mjpeg_rate(addr: SocketAddr, path: &str, time: Duration) -> Fallible<f64> {
    const MARK: &[u8] = b"image/jpeg";
    let mut s = std::net::TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: {addr}\r\n\r\n")?;
    // The headers' own mark of a JPEG isn't one: they say `multipart`.
    let (mut first, mut last, mut frames) = (None, None, 0_u32);
    let (mut tail, mut buffer) = (Vec::new(), [0_u8; 1 << 16]);
    while first.is_none_or(|first: std::time::Instant| first.elapsed() < time) {
        // A read with a timeout is ended by any signal to the process, SA_RESTART or not
        // (signal(7)): it is read again, as `mjpeg_frame`'s is.
        let n = match s.read(&mut buffer) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{path}: {e}").into()),
        };
        if n == 0 {
            return Err(format!("{path}: the stream ended").into());
        }
        tail.extend_from_slice(&buffer[..n]);
        for _ in tail.windows(MARK.len()).filter(|w| *w == MARK) {
            let now = std::time::Instant::now();
            first.get_or_insert(now);
            last = Some(now);
            frames += 1;
        }
        // A mark may straddle two reads.
        tail.drain(..tail.len().saturating_sub(MARK.len() - 1));
    }
    let (Some(first), Some(last)) = (first, last) else {
        return Err(format!("{path}: no frame").into());
    };
    Ok(f64::from(frames - 1) / (last - first).as_secs_f64())
}

/// A JPEG's mean sample.
pub fn mean(jpeg: &[u8]) -> Fallible<f64> {
    let image = tetera_imaging::jpeg::decode_rgb(jpeg)?;
    Ok(image.data().iter().map(|&v| f64::from(v)).sum::<f64>() / image.data().len() as f64)
}

/// `POST /extensions/packages`: the status and the answer.
pub fn upload(addr: SocketAddr, package: &[u8]) -> Fallible<(u16, Value)> {
    let head = format!(
        "POST {PACKAGES} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        package.len()
    );
    exchange(addr, &[head.as_bytes(), package].concat())
}

/// `GET path`: its JSON.
pub fn get(addr: SocketAddr, path: &str) -> Fallible<Value> {
    let head = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    Ok(exchange(addr, head.as_bytes())?.1)
}

/// `PUT path` with `body`: the answer's status.
pub fn put(addr: SocketAddr, path: &str, body: Value) -> Fallible<u16> {
    let body = body.to_string();
    let head = format!(
        "PUT {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    Ok(exchange(addr, head.as_bytes())?.0)
}

/// `GET path`: its bytes.
pub fn download(addr: SocketAddr, path: &str) -> Fallible<Vec<u8>> {
    Ok(download_with_head(addr, path)?.1)
}

/// `GET path`: its head, the status line and the headers, and its bytes.
pub fn download_with_head(addr: SocketAddr, path: &str) -> Fallible<(String, Vec<u8>)> {
    let mut s = std::net::TcpStream::connect(addr)?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n");
    let end = end.ok_or("an answer")?;
    let head = String::from_utf8_lossy(&answer[..end]).into_owned();
    if !answer.starts_with(b"HTTP/1.1 200") {
        return Err(head.into());
    }
    answer.drain(..end + 4);
    Ok((head, answer))
}

/// Invokes `path` with `body`, waiting for it to end: its output.
pub fn invoke(addr: SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let body = body.to_string();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let (_, started) = exchange(addr, head.as_bytes())?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = get(addr, &href)?;
        match now["status"].as_str() {
            Some("pending" | "running") => std::thread::sleep(Duration::from_millis(10)),
            Some("completed") => return Ok(now["output"].clone()),
            _ => return Err(format!("{path}: {now}").into()),
        }
    }
}

/// The stage's z at which the section's middle at (`x`, `y`) is in focus, µm: the
/// simulation's ground truth (P3.05a′).
pub fn focus(addr: SocketAddr, x: f64, y: f64) -> Fallible<f64> {
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": { "x": [x, x], "y": [y, y] }, "step": 1.0, "nuclei": false }),
    )?;
    truth["middle_z_um"][0]
        .as_f64()
        .ok_or_else(|| format!("no focus at ({x}, {y}): {truth}").into())
}

/// The truth's tissue (P3.09a; shared since P3.09b′) on a grid `step` µm apart over the rectangle `[x0, y0, x1, y1]`: its
/// width, and its points row by row from the least y.
pub fn truth(
    addr: SocketAddr,
    [x0, y0, x1, y1]: [f64; 4],
    step: f64,
) -> Fallible<(usize, Vec<f64>)> {
    let region = json!({ "x": [x0, x1], "y": [y0, y1] });
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": step, "nuclei": false }),
    )?;
    let width = truth["size"][0]
        .as_u64()
        .ok_or_else(|| format!("no size: {truth}"))? as usize;
    let tissue: Vec<f64> = truth["tissue"]
        .as_array()
        .ok_or("no mask")?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    Ok((width, tissue))
}

/// The tissue nearest `middle`, on the truth's grid 50 µm apart within 1 mm of it: wholly
/// tissue, so that autofocus has something to find.
pub fn nearest_tissue(addr: SocketAddr, middle: [f64; 2]) -> Fallible<[f64; 2]> {
    let [mx, my] = middle;
    let step = 50.0;
    let (width, tissue) = truth(
        addr,
        [mx - 1_000.0, my - 1_000.0, mx + 1_000.0, my + 1_000.0],
        step,
    )?;
    (0..tissue.len())
        .filter(|&i| tissue[i] >= 0.99)
        .map(|i| {
            let x = mx - 1_000.0 + (i % width) as f64 * step;
            let y = my - 1_000.0 + (i / width) as f64 * step;
            [x, y]
        })
        .min_by(|a, b| {
            let d = |p: &[f64; 2]| (p[0] - mx).hypot(p[1] - my);
            d(a).total_cmp(&d(b))
        })
        .ok_or_else(|| format!("no tissue within 1 mm of {middle:?}").into())
}

/// Job `id`, once it has ended, within two minutes.
pub fn wait_job(addr: SocketAddr, id: &str) -> Fallible<Value> {
    for _ in 0..12_000 {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("job {id} never ended").into())
}

/// Sends `request`: the answer's status and JSON.
pub fn exchange(addr: SocketAddr, request: &[u8]) -> Fallible<(u16, Value)> {
    let mut s = std::net::TcpStream::connect(addr)?;
    s.write_all(request)?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |at| at + 4);
    let head = String::from_utf8_lossy(&answer[..end]);
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok((
        status,
        serde_json::from_slice(&answer[end..]).unwrap_or(Value::Null),
    ))
}
