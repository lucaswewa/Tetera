//! The preview's stream over a real socket (ADR-0019): frames and their headers, the
//! acknowledgement window, a slow client, the client's state, and the sessions open.

use crate::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use crate::server::{Roots, build};
use crate::tests::Scratch;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tetera_acquire::protocol::Header;
use tetera_core::frame::format::BayerPattern;
use tetera_core::frame::pool::HostAllocator;
use tetera_core::{Clock, FrameLayout, FramePool, PixelFormat};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

/// The server for a test instrument on a loopback port, until it drops.
struct Served {
    addr: SocketAddr,
    instrument: Arc<Instrument>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    _scratch: Scratch,
}

impl Served {
    async fn start() -> Self {
        let scratch = Scratch::new();
        let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
        // On a real-time clock, so the frames' times in UTC are the wall clock's.
        let instrument = Arc::new(
            Instrument::new(
                &SimulatorConfig {
                    gpu: false,
                    sensor: SensorSize::Tiny,
                    ..SimulatorConfig::default()
                },
                &ObjectivesConfig::default(),
            )
            .unwrap(),
        );
        let service = build(instrument.clone(), roots).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(service.serve(listener, async move {
            let _ = stopped.await;
        }));
        Self {
            addr,
            instrument,
            stop: Some(stop),
            _scratch: scratch,
        }
    }

    async fn socket(&self) -> Socket {
        let url = format!("ws://{}/preview/stream", self.addr);
        tokio_tungstenite::connect_async(url).await.unwrap().0
    }

    /// `GET path`'s JSON, over a plain socket.
    async fn get(&self, path: &str) -> Value {
        self.http("GET", path, "").await
    }

    /// `PUT path` with `body`, over a plain socket: its answer's status line.
    async fn put(&self, path: &str, body: &Value) -> String {
        let answer = self.raw("PUT", path, &body.to_string()).await;
        answer.lines().next().unwrap_or_default().to_string()
    }

    async fn http(&self, method: &str, path: &str, body: &str) -> Value {
        let answer = self.raw(method, path, body).await;
        let body = answer.split_once("\r\n\r\n").expect("a body").1;
        serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {answer}"))
    }

    async fn raw(&self, method: &str, path: &str, body: &str) -> String {
        use std::io::{Read, Write};
        let addr = self.addr;
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        tokio::task::spawn_blocking(move || {
            let mut s = std::net::TcpStream::connect(addr).unwrap();
            s.write_all(request.as_bytes()).unwrap();
            let mut answer = String::new();
            s.read_to_string(&mut answer).unwrap();
            answer
        })
        .await
        .unwrap()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

/// Publishes frames into the instrument's bus every `every`, each exposed now, until it
/// drops: the last frame's number.
struct Publisher {
    last: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Publisher {
    fn start(instrument: &Arc<Instrument>, every: Duration) -> Self {
        Self::start_with(instrument, every, (256, 192), |_, _| 90)
    }

    /// Frames `size` across and down, each site `site(x, y)`.
    fn start_with(
        instrument: &Arc<Instrument>,
        every: Duration,
        (width, height): (u32, u32),
        site: impl Fn(u32, u32) -> u8 + Send + 'static,
    ) -> Self {
        let (last, stop) = (
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let (bus, clock) = (instrument.bus.clone(), instrument.clock.clone());
        let (seen, stopping) = (last.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let format = PixelFormat::Bayer8 {
                pattern: BayerPattern::Rggb,
            };
            let layout = FrameLayout::new(format, width, height).unwrap();
            let stride = layout.stride;
            let pool = FramePool::new(layout, 8, &HostAllocator).unwrap();
            let mut seq = 0;
            while !stopping.load(Ordering::Relaxed) {
                seq += 1;
                let mut f = pool.take(Duration::from_secs(5)).unwrap();
                for (y, row) in f.data_mut().chunks_mut(stride).enumerate() {
                    for (x, v) in row.iter_mut().take(width as usize).enumerate() {
                        *v = site(x as u32, y as u32);
                    }
                }
                let now = clock.now();
                let meta = f.meta_mut();
                meta.seq = seq;
                meta.exposure_start = now;
                meta.exposure_end = now;
                bus.publish(f.freeze());
                seen.store(seq, Ordering::Relaxed);
                std::thread::sleep(every);
            }
        });
        Self {
            last,
            stop,
            thread: Some(thread),
        }
    }

    fn last(&self) -> u64 {
        self.last.load(Ordering::Relaxed)
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The next frame within `within`, skipping text.
async fn frame(socket: &mut Socket, within: Duration) -> Option<(Header, Vec<u8>)> {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        match tokio::time::timeout_at(deadline, socket.next())
            .await
            .ok()??
        {
            Ok(Message::Binary(b)) => {
                let (h, jpeg) = Header::parse(&b).unwrap();
                return Some((h, jpeg.to_vec()));
            }
            Ok(_) => {}
            Err(e) => panic!("{e}"),
        }
    }
}

/// The next text message within `within`, skipping frames.
async fn text(socket: &mut Socket, within: Duration) -> Option<Value> {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        match tokio::time::timeout_at(deadline, socket.next())
            .await
            .ok()??
        {
            Ok(Message::Text(t)) => return serde_json::from_str(t.as_str()).ok(),
            Ok(_) => {}
            Err(e) => panic!("{e}"),
        }
    }
}

async fn send(socket: &mut Socket, state: Value) {
    socket.send(Message::text(state.to_string())).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_gets_two_frames_until_it_acknowledges_them() {
    let _cpu = crate::tests::CPU.read().await;
    let served = Served::start().await;
    let mut socket = served.socket().await;
    send(
        &mut socket,
        json!({"width": 64, "height": 64, "quality": 70}),
    )
    .await;
    let publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    // The state applies from the session's next preview: one made before it came takes the
    // defaults, and is acknowledged here.
    let (a, jpeg) = loop {
        let (h, jpeg) = frame(&mut socket, Duration::from_secs(10))
            .await
            .expect("a frame");
        if h.width == 64 {
            break (h, jpeg);
        }
        let ack = json!({"width": 64, "height": 64, "quality": 70, "ack": h.seq});
        send(&mut socket, ack).await;
    };
    let (b, _) = frame(&mut socket, Duration::from_secs(10))
        .await
        .expect("a second");
    assert!(b.seq > a.seq);
    assert_eq!(
        (a.width, a.height, a.quality, a.lowered),
        (64, 48, 70, false)
    );
    assert_eq!(&jpeg[..2], &[0xff, 0xd8]);
    let decoded = tetera_imaging::jpeg::decode_rgb(&jpeg).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (64, 48));
    let clock = &served.instrument.clock;
    let now_us = clock.utc(clock.now()).unix_nanos() / 1_000;
    assert!(a.exposure_end_utc_us <= a.sent_utc_us && a.sent_utc_us <= now_us);
    assert!(
        now_us - a.exposure_end_utc_us < 5_000_000,
        "exposed moments ago"
    );
    assert!(
        frame(&mut socket, Duration::from_millis(300))
            .await
            .is_none(),
        "no third before an acknowledgement"
    );
    send(
        &mut socket,
        json!({"width": 64, "height": 64, "quality": 70, "ack": a.seq}),
    )
    .await;
    let (c, _) = frame(&mut socket, Duration::from_secs(10))
        .await
        .expect("a third");
    assert!(c.seq > b.seq, "newer than the last sent");
    assert!(
        c.latency_us.is_some_and(|us| us >= 300_000),
        "a's latency, acknowledged after 300 ms: {:?}",
        c.latency_us
    );
    assert!(
        frame(&mut socket, Duration::from_millis(300))
            .await
            .is_none(),
        "two in flight again"
    );
    drop(publisher);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_client_never_gets_a_stale_frame_and_its_link_steps_down() {
    let _cpu = crate::tests::CPU.read().await;
    let served = Served::start().await;
    let mut socket = served.socket().await;
    let publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    let started = Instant::now();
    let mut got = Vec::new();
    while started.elapsed() < Duration::from_millis(3_500) {
        let (h, _) = frame(&mut socket, Duration::from_secs(10))
            .await
            .expect("a frame");
        let behind = publisher.last() - h.seq;
        got.push((h, behind));
        // Painting takes this client 300 ms: a frame left waiting for the window would be that
        // old when sent, well apart from a fresh one's few ms, even on a loaded machine.
        tokio::time::sleep(Duration::from_millis(300)).await;
        send(
            &mut socket,
            json!({"width": 128, "height": 128, "ack": h.seq}),
        )
        .await;
    }
    drop(publisher);
    assert!(got.len() >= 8, "{}", got.len());
    let worst = got.iter().map(|(_, behind)| *behind).max().unwrap();
    let oldest = got
        .iter()
        .map(|(h, _)| h.sent_utc_us - h.exposure_end_utc_us)
        .max()
        .unwrap();
    // The second of the two in flight waits a paint, 30 frames, before it is read.
    assert!(
        worst <= 45,
        "a frame 45 behind the newest is stale: {worst}"
    );
    // Each frame was the newest when it was sent: none had waited for the window to open.
    assert!(oldest <= 200_000, "a frame {oldest} µs old when sent");
    let last = got.last().unwrap().0;
    assert!(
        last.lowered && last.quality <= 60,
        "the link stepped down: {last:?}"
    );
    // Each frame after the first carries the last acknowledged one's latency: at least the
    // client's 300 ms of painting, and less than the window's two paints and some.
    assert!(
        got.iter().skip(2).all(|(h, _)| h
            .latency_us
            .is_some_and(|us| (300_000..1_000_000).contains(&us))),
        "{:?}",
        got.iter().map(|(h, _)| h.latency_us).collect::<Vec<_>>()
    );
    let sessions = served.get("/preview/sessions").await;
    assert_eq!(sessions.as_array().map(Vec::len), Some(1), "{sessions}");
    assert_eq!(sessions[0]["id"], 1, "numbered from 1");
    assert!(sessions[0]["link_step"].as_u64() >= Some(1));
    assert!(sessions[0]["latency"].as_f64().is_some_and(|ms| ms > 250.0));
    drop(socket);
    for _ in 0..100 {
        if served.get("/preview/sessions").await == json!([]) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the session outlived its socket");
}

/// A client asking for previews 128 across at `rate` a second at most, each painted for
/// `paint` before it is acknowledged: the headers of its frames over `span`, from its first
/// at that size, and its socket, still open.
async fn client(
    mut socket: Socket,
    rate: f64,
    paint: Duration,
    span: Duration,
) -> (Vec<Header>, Socket) {
    let state =
        |ack: Option<u64>| json!({"width": 128, "height": 128, "max_rate": rate, "ack": ack});
    send(&mut socket, state(None)).await;
    let mut got = Vec::new();
    let mut started = None;
    while started.is_none_or(|t: Instant| t.elapsed() < span) {
        let (h, _) = frame(&mut socket, Duration::from_secs(10))
            .await
            .expect("a frame");
        if h.width == 128 {
            started.get_or_insert_with(Instant::now);
            got.push(h);
        }
        tokio::time::sleep(paint).await;
        send(&mut socket, state(Some(h.seq))).await;
    }
    (got, socket)
}

/// Previews a second, over the frames sent.
fn rate(got: &[Header]) -> f64 {
    let (first, last) = (got.first().unwrap(), got.last().unwrap());
    (got.len() - 1) as f64 / ((last.sent_utc_us - first.sent_utc_us) as f64 / 1e6)
}

#[tokio::test(flavor = "multi_thread")]
async fn three_clients_keep_their_rates_and_a_slow_ones_link_steps_down_alone() {
    let _cpu = crate::tests::CPU.read().await;
    let served = Served::start().await;
    let (a, b, c) = (
        served.socket().await,
        served.socket().await,
        served.socket().await,
    );
    let publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    let span = Duration::from_secs(4);
    let (a, b, c) = tokio::join!(
        client(a, 10.0, Duration::ZERO, span),
        client(b, 25.0, Duration::ZERO, span),
        // Painting takes this one 300 ms: the window holds its previews back.
        client(c, 30.0, Duration::from_millis(300), span),
    );
    let sessions = served.get("/preview/sessions").await;
    drop(publisher);
    let ((a, _a), (b, _b), (c, _c)) = (a, b, c);
    let (ra, rb) = (rate(&a), rate(&b));
    // Each at its own rate, the frames coming at 100 a second: none slowed by another.
    assert!(
        (7.0..=10.5).contains(&ra),
        "a, at most 10 a second: {ra:.1}"
    );
    assert!(
        (17.0..=25.5).contains(&rb),
        "b, at most 25 a second: {rb:.1}"
    );
    assert!(
        a.iter().chain(&b).all(|h| !h.lowered && h.quality == 80),
        "the quick clients' links stayed at their best"
    );
    let last = c.last().unwrap();
    assert!(
        last.lowered && last.quality <= 60,
        "the slow client's link stepped down: {last:?}"
    );
    let steps: Vec<_> = sessions
        .as_array()
        .expect("the sessions")
        .iter()
        .map(|s| (s["params"]["max_rate"].as_f64(), s["link_step"].as_u64()))
        .collect();
    assert_eq!(steps.len(), 3, "{sessions}");
    for (max_rate, step) in steps {
        assert_eq!(
            step.is_some_and(|s| s > 0),
            max_rate == Some(30.0),
            "{max_rate:?} at step {step:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_and_a_balance_a_live_view_cant_make_are_refused_and_the_view_goes_on() {
    let _cpu = crate::tests::CPU.read().await;
    let served = Served::start().await;
    let mut socket = served.socket().await;
    let _publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    let (first, _) = frame(&mut socket, Duration::from_secs(10)).await.unwrap();
    send(&mut socket, json!({"ack": first.seq})).await;
    let fine = json!({"width": 96, "height": 96, "quality": 55, "max_rate": 30.0});
    assert!(served.put("/preview/defaults", &fine).await.contains(" 20"));
    // What a session can't make: each refused, and the defaults left as they were.
    for (part, value) in [
        ("quality", json!(0)),
        ("quality", json!(101)),
        ("max_rate", json!(0.0)),
        ("width", json!(8)),
        ("height", json!(9_000)),
    ] {
        let mut bad = fine.clone();
        bad[part] = value;
        let answer = served.put("/preview/defaults", &bad).await;
        assert!(answer.contains(" 422"), "{part}: {answer}");
    }
    let kept = served.http("GET", "/preview/defaults", "").await;
    assert_eq!(
        (kept["quality"].clone(), kept["max_rate"].clone()),
        (json!(55), json!(30.0))
    );
    for gain in ["red", "green", "blue"] {
        let mut balance = json!({"red": 1.2, "green": 1.0, "blue": 1.4});
        balance[gain] = json!(0.0);
        let answer = served.put("/camera/white_balance", &balance).await;
        assert!(answer.contains(" 422"), "{gain}: {answer}");
    }
    // The view goes on, at the defaults kept.
    for _ in 0..3 {
        let (h, _) = frame(&mut socket, Duration::from_secs(10))
            .await
            .expect("the view goes on");
        send(&mut socket, json!({"ack": h.seq})).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_says_nothing_gets_the_defaults_and_the_cameras_white_balance() {
    let _cpu = crate::tests::CPU.read().await;
    let served = Served::start().await;
    let defaults = json!({"width": 96, "height": 96, "quality": 55});
    assert!(
        served
            .put("/preview/defaults", &defaults)
            .await
            .contains(" 20")
    );
    let warm = json!({"red": 2.0, "green": 1.0, "blue": 1.0});
    assert!(
        served
            .put("/camera/white_balance", &warm)
            .await
            .contains(" 20")
    );
    let mut socket = served.socket().await;
    let _publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    let (h, jpeg) = frame(&mut socket, Duration::from_secs(10)).await.unwrap();
    assert_eq!((h.width, h.height, h.quality), (96, 72, 55));
    let rgb = tetera_imaging::jpeg::decode_rgb(&jpeg).unwrap();
    let sum = |c: usize| -> f64 {
        rgb.data()
            .iter()
            .skip(c)
            .step_by(3)
            .map(|&v| f64::from(v))
            .sum()
    };
    assert!(
        sum(0) > 1.2 * sum(1),
        "red's gain: {} against {}",
        sum(0),
        sum(1)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_clients_state_changes_its_preview_and_a_bad_one_is_answered() {
    let _cpu = crate::tests::CPU.read().await;
    let served = Served::start().await;
    let mut socket = served.socket().await;
    let _publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    let (first, _) = frame(&mut socket, Duration::from_secs(10)).await.unwrap();
    assert_eq!(
        (first.width, first.height),
        (256, 192),
        "the defaults: the whole frame"
    );
    let whole = tetera_core::Rect::new(0, 0, 256, 192);
    assert_eq!(
        first.shown.map(|s| (s.frame, s.region)),
        Some(((256, 192), whole)),
        "it says it shows the whole frame"
    );
    send(
        &mut socket,
        json!({"width": 32, "height": 32, "ack": first.seq}),
    )
    .await;
    let smaller = loop {
        let (h, _) = frame(&mut socket, Duration::from_secs(10)).await.unwrap();
        send(
            &mut socket,
            json!({"width": 32, "height": 32, "ack": h.seq}),
        )
        .await;
        if h.width == 32 {
            break h;
        }
    };
    assert_eq!(smaller.height, 24);
    // A region: the frames that come say they show it.
    let region = json!({"x": 64, "y": 32, "width": 96, "height": 64});
    let state = |ack: u64| json!({"width": 32, "height": 32, "roi": region, "ack": ack});
    send(&mut socket, state(smaller.seq)).await;
    let cropped = loop {
        let (h, _) = frame(&mut socket, Duration::from_secs(10)).await.unwrap();
        send(&mut socket, state(h.seq)).await;
        if h.shown.is_some_and(|s| s.region != whole) {
            break h;
        }
    };
    assert_eq!(
        cropped.shown.map(|s| (s.frame, s.region)),
        Some(((256, 192), tetera_core::Rect::new(64, 32, 96, 64)))
    );
    assert_eq!(
        (cropped.width, cropped.height),
        (32, 21),
        "the region, fitted"
    );
    send(
        &mut socket,
        json!({"width": 32, "height": 32, "ack": cropped.seq}),
    )
    .await;
    for bad in [
        json!({"width": 32, "height": 32, "quality": 0}),
        json!({"zoom": 2}),
        json!("wide"),
    ] {
        send(&mut socket, bad.clone()).await;
        let answer = text(&mut socket, Duration::from_secs(10)).await;
        assert!(answer.is_some_and(|a| a["error"].is_string()), "{bad}");
    }
    socket.send(Message::text("not JSON")).await.unwrap();
    assert!(
        text(&mut socket, Duration::from_secs(10))
            .await
            .is_some_and(|a| a["error"].is_string())
    );
    // The frames that came while the errors were read went unacknowledged: acknowledging
    // every frame so far opens the window again.
    send(
        &mut socket,
        json!({"width": 32, "height": 32, "ack": u64::MAX}),
    )
    .await;
    let (still, _) = frame(&mut socket, Duration::from_secs(10)).await.unwrap();
    assert_eq!(still.width, 32, "the last good state holds");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_mjpeg_stream_ends_with_the_server_at_once() {
    let _cpu = crate::tests::CPU.read().await;
    use std::io::{Read, Write};
    let served = Served::start().await;
    let _publisher = Publisher::start(&served.instrument, Duration::from_millis(10));
    let addr = served.addr;
    let (part_seen, seen) = tokio::sync::oneshot::channel();
    let reader = tokio::task::spawn_blocking(move || {
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        s.write_all(b"GET /api/v1/preview/mjpeg?width=64&height=64 HTTP/1.1\r\nHost: test\r\n\r\n")
            .unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut got = Vec::new();
        let mut buf = [0u8; 65_536];
        while !got.windows(14).any(|w| w == b"--tetera-frame") {
            let n = s.read(&mut buf).expect("a part within 10 s");
            assert!(n > 0, "the stream ended early");
            got.extend_from_slice(&buf[..n]);
        }
        let _ = part_seen.send(());
        // Then to its end, which a stream that ignores the shutdown never reaches: its parts
        // keep coming.
        let deadline = Instant::now() + Duration::from_secs(10);
        while s.read(&mut buf).expect("the end within 10 s") > 0 {
            assert!(Instant::now() < deadline, "the stream outlived the server");
        }
        Instant::now()
    });
    seen.await.unwrap();
    let stopping = Instant::now();
    drop(served);
    let ended = reader.await.unwrap();
    assert!(
        ended.duration_since(stopping) < Duration::from_secs(2),
        "the stream ended {:?} after the server began to stop, not after its 5 s grace",
        ended.duration_since(stopping)
    );
}

/// The live statistics once one of a frame after `seq` is worked out, within 10 s.
async fn statistics_after(served: &Served, seq: u64) -> Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let stats = served.get("/preview/statistics").await;
        if stats["seq"].as_u64().is_some_and(|s| s > seq) {
            return stats;
        }
        assert!(Instant::now() < deadline, "no statistics after frame {seq}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_statistics_region_is_checked_against_the_frame_and_applies_from_the_next_frame() {
    let served = Served::start().await;
    // The camera's frames, as its mode makes them, their left half dark, their right bright.
    let camera = &served.instrument.camera;
    let layout = camera.capabilities().layout(&camera.config()).unwrap();
    let (w, h) = (layout.width, layout.height);
    assert!(w % 4 == 0 && h % 4 == 0 && w >= 16 && h >= 16, "{w} × {h}");
    let half = w / 2;
    let publisher = Publisher::start_with(
        &served.instrument,
        Duration::from_millis(10),
        (w, h),
        move |x, _| if x < half { 40 } else { 200 },
    );
    let path = "/preview/statistics_region";
    let unset = json!({"roi": null, "row": null, "column": null});
    assert_eq!(served.get(path).await, unset);
    let whole = statistics_after(&served, 0).await;
    assert_eq!(
        (&whole["region"], &whole["row"], &whole["column"]),
        (
            &json!({"x": 0, "y": 0, "width": w, "height": h}),
            &json!(h / 2),
            &json!(w / 2)
        )
    );
    assert_eq!(whole["roi"][1]["mean"], json!(120.0));
    for bad in [
        json!({"roi": {"x": 2, "y": 2, "width": 0, "height": 4}}),
        json!({"roi": {"x": w - 6, "y": 0, "width": 8, "height": 8}}),
        json!({"roi": {"x": 0, "y": h - 2, "width": 8, "height": 4}}),
        json!({"row": h}),
        json!({"column": w}),
        json!({"rows": 7}),
    ] {
        let answer = served.put(path, &bad).await;
        assert!(answer.contains(" 422 "), "{bad}: {answer}");
    }
    assert_eq!(served.get(path).await, unset, "nothing refused is kept");
    // A region in the dark half; the last row, and the last column, in the bright half.
    let roi = json!({"x": 2, "y": 2, "width": half - 4, "height": h - 4});
    let set = json!({"roi": roi, "row": h - 1, "column": w - 1});
    let answer = served.put(path, &set).await;
    assert!(answer.starts_with("HTTP/1.1 2"), "{answer}");
    let before = publisher.last();
    assert_eq!(served.get(path).await, set);
    // From the frame after `before`: one published before the write may have been taken.
    let after = statistics_after(&served, before + 1).await;
    assert_eq!(
        (&after["region"], &after["row"], &after["column"]),
        (&roi, &json!(h - 1), &json!(w - 1))
    );
    for c in 0..3 {
        assert_eq!(after["roi"][c]["mean"], json!(40.0), "{c}");
    }
    assert_eq!(after["roi"][0]["count"], json!((half - 4) * (h - 4) / 4));
    let down = after["column_profile"][1].as_array().unwrap();
    assert!(
        down.len() == (h / 2) as usize && down.iter().all(|v| v == &json!(200.0)),
        "{down:?}"
    );
    // Back to the server's own.
    assert!(served.put(path, &json!({})).await.starts_with("HTTP/1.1 2"));
    let before = publisher.last();
    let again = statistics_after(&served, before + 1).await;
    assert_eq!(again["region"], whole["region"]);
    assert_eq!(
        (&again["row"], &again["column"]),
        (&whole["row"], &whole["column"])
    );
    drop(publisher);
}
