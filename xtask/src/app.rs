//! `cargo xtask app` (P4.01b, ADR-0036): the app, built and served by the server.
//!
//! - **Plainly,** it builds the app and the release `tetera-server`, and runs the server with
//!   `configs/tetera.toml`, or `--config`'s (P5.03c″), and `--web web/dist`, on 8310 or
//!   `--port`, until it is stopped.
//! - **`--dev`** runs the release server without the app, then Vite on 8380, which calls the
//!   server directly through its CORS (Q75). Vite is run as itself, not through npm, so its
//!   process is the one started: Ctrl-C in the terminal reaches both, and when either ends,
//!   the other is stopped by its id.
//! - **`--smoke`** builds the app and the debug server, and runs it on a port the system picks,
//!   the simulator on the CPU with the small sensor, its data in a folder of its own. It loads
//!   `/`, then each file the page names, checks each one's type, and stops the server.

use crate::web;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How the app is run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Built, and served by the release server.
    Serve,
    /// Served by Vite, beside the release server.
    Dev,
    /// Built, served by the debug server on a port the system picks, and checked.
    Smoke,
}

/// What `cargo xtask app` was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// How.
    pub mode: Mode,
    /// The server's port; the configuration's, 8310, when not given. Not for `--smoke`.
    pub port: Option<u16>,
    /// The server's configuration, from where `cargo xtask` runs; `configs/tetera.toml` when
    /// not given (P5.03c″). Not for `--smoke`, which has its own.
    pub config: Option<PathBuf>,
}

/// Reads `cargo xtask app`'s options.
pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        mode: Mode::Serve,
        port: None,
        config: None,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dev" if opts.mode == Mode::Serve => opts.mode = Mode::Dev,
            "--smoke" if opts.mode == Mode::Serve => opts.mode = Mode::Smoke,
            "--dev" | "--smoke" => return Err("choose one of --dev and --smoke".into()),
            "--port" => {
                let v = args.next().ok_or("--port needs a value")?;
                opts.port = Some(
                    v.parse()
                        .map_err(|_| format!("--port takes a port, not `{v}`"))?,
                );
            }
            "--config" => {
                let v = args.next().ok_or("--config needs a file")?;
                opts.config = Some(PathBuf::from(v));
            }
            other => return Err(format!("unknown option `{other}` for app")),
        }
    }
    if opts.mode == Mode::Smoke && opts.port.is_some() {
        return Err("--smoke picks its own port".into());
    }
    if opts.mode == Mode::Smoke && opts.config.is_some() {
        return Err("--smoke has a configuration of its own".into());
    }
    Ok(opts)
}

/// A command to run: the program, its arguments, and the folder it runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmd {
    /// The program.
    pub program: String,
    /// Its arguments.
    pub args: Vec<String>,
    /// Where it runs.
    pub dir: PathBuf,
}

impl Cmd {
    pub(crate) fn new(program: impl Into<String>, args: &[&str], dir: &Path) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            dir: dir.to_path_buf(),
        }
    }

    pub(crate) fn command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args).current_dir(&self.dir);
        cmd
    }
}

impl std::fmt::Display for Cmd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.program, self.args.join(" "))
    }
}

/// The commands that build what `mode` runs, in the workspace at `root`: `npm ci` when
/// `install` says so, the app's build unless Vite serves it, then the server's.
pub fn builds(root: &Path, mode: Mode, install: bool) -> Vec<Cmd> {
    let web = root.join(web::DIR);
    let npm = web::npm();
    let mut cmds = Vec::new();
    if install {
        cmds.push(Cmd::new(&npm, &["ci"], &web));
    }
    if mode != Mode::Dev {
        cmds.push(Cmd::new(&npm, &["run", "build"], &web));
    }
    let release: &[&str] = if mode == Mode::Smoke {
        &[]
    } else {
        &["--release"]
    };
    let mut cargo = vec!["build", "--locked"];
    cargo.extend_from_slice(release);
    cargo.extend_from_slice(&["-p", "tetera-server"]);
    cmds.push(Cmd::new("cargo", &cargo, root));
    cmds
}

/// The command that runs the server for `opts`, in the workspace at `root`; `config` is the
/// smoke run's own.
pub fn server(root: &Path, opts: &Options, config: &Path) -> Cmd {
    let profile = if opts.mode == Mode::Smoke {
        "debug"
    } else {
        "release"
    };
    let program = root.join("target").join(profile).join("tetera-server");
    let config = config.display().to_string();
    let mut args = vec!["--config", &config];
    let dist = root.join(web::DIR).join("dist").display().to_string();
    if opts.mode != Mode::Dev {
        args.extend(["--web", &dist]);
    }
    let port = opts.port.map(|p| p.to_string());
    if let Some(port) = &port {
        args.extend(["--port", port]);
    }
    Cmd::new(program.display().to_string(), &args, root)
}

/// The configuration the server runs with, for `opts`, in the workspace at `root`: `--config`'s,
/// from `cwd` where `cargo xtask` runs, or the shipped one.
pub fn config(root: &Path, opts: &Options, cwd: &Path) -> PathBuf {
    match &opts.config {
        Some(path) => cwd.join(path),
        None => root.join("configs/tetera.toml"),
    }
}

/// The command that runs Vite for `--dev`: Vite itself, not npm, so its process is the one
/// stopped; told where the server is.
pub fn vite(root: &Path) -> Cmd {
    let web = root.join(web::DIR);
    Cmd::new(
        web.join("node_modules/.bin/vite").display().to_string(),
        &["--port", "8380", "--strictPort"],
        &web,
    )
}

/// The smoke run's configuration: port 0, its data in `dir`, the simulator on the CPU with
/// the small sensor, the shipped objectives, power as dry runs.
pub fn smoke_config(root: &Path, dir: &Path) -> String {
    let catalogue = root.join("configs/objectives.toml").display().to_string();
    let data = dir.join("data").display().to_string();
    format!(
        "[server]\nport = 0\n[data]\nroot = {data:?}\n[simulator]\ngpu = false\nsensor = \"small\"\n\
         [objectives]\ncatalogue = {catalogue:?}\n[power]\ndry_run = true\n"
    )
}

/// Where `cargo xtask` runs.
fn cwd() -> Result<PathBuf, String> {
    std::env::current_dir().map_err(|e| format!("where this runs can't be read: {e}"))
}

/// `cargo xtask app`: whether it ran as asked.
pub fn run(root: &Path, opts: &Options) -> Result<bool, String> {
    let install = web::ci_needed(&root.join(web::DIR))?.is_some();
    for cmd in builds(root, opts.mode, install) {
        println!("app: {cmd}");
        let status = cmd
            .command()
            .status()
            .map_err(|e| format!("{} didn't start: {e}", cmd.program))?;
        if !status.success() {
            return Ok(false);
        }
        if cmd.args == ["ci"] {
            web::record_lock(&root.join(web::DIR))?;
        }
    }
    match opts.mode {
        Mode::Serve => {
            let cmd = server(root, opts, &config(root, opts, &cwd()?));
            println!("app: {cmd}");
            let status = cmd.command().status().map_err(|e| e.to_string())?;
            Ok(status.success())
        }
        Mode::Dev => dev(root, opts),
        Mode::Smoke => smoke(root, opts),
    }
}

/// The release server, then Vite; until either ends, when the other is stopped.
fn dev(root: &Path, opts: &Options) -> Result<bool, String> {
    let cmd = server(root, opts, &config(root, opts, &cwd()?));
    println!("app: {cmd}");
    let (mut server, address) = start(&cmd, true)?;
    let cmd = vite(root);
    println!("app: {cmd}, the server at http://{address}");
    let mut vite = match cmd
        .command()
        .env("VITE_TETERA_SERVER", format!("http://{address}"))
        .spawn()
    {
        Ok(vite) => vite,
        Err(e) => {
            stop(&mut server);
            return Err(format!("Vite didn't start: {e}"));
        }
    };
    loop {
        if let Some(status) = vite.try_wait().map_err(|e| e.to_string())? {
            println!("app: Vite ended ({status}); stopping the server");
            return Ok(stop(&mut server).is_some_and(|s| s.success()) && status.success());
        }
        if let Some(status) = server.try_wait().map_err(|e| e.to_string())? {
            println!("app: the server ended ({status}); stopping Vite");
            stop(&mut vite);
            return Ok(status.success());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The debug server on a port the system picks, the page and each file it names loaded.
fn smoke(root: &Path, opts: &Options) -> Result<bool, String> {
    let dir = std::env::temp_dir().join(format!("tetera-app-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let config = dir.join("tetera.toml");
    std::fs::write(&config, smoke_config(root, &dir)).map_err(|e| e.to_string())?;
    let cmd = server(root, opts, &config);
    println!("app: {cmd}");
    let (mut server, address) = start(&cmd, false)?;
    let checked = check(&address);
    let stopped = stop(&mut server);
    let _ = std::fs::remove_dir_all(&dir);
    let files = checked?;
    for (path, kind) in &files {
        println!("app: {path}: 200, {kind}");
    }
    let stopped = stopped.is_some_and(|s| s.success());
    println!(
        "app --smoke: {}; the page and {} files from the server at http://{address}{}",
        if stopped { "pass" } else { "FAIL" },
        files.len() - 1,
        if stopped {
            ""
        } else {
            ", which didn't stop cleanly"
        }
    );
    Ok(stopped)
}

/// How long the server may take to say it listens.
const READY: Duration = Duration::from_secs(120);

/// How long the server may take to stop when asked.
const STOP: Duration = Duration::from_secs(30);

/// Starts `cmd` and waits for its listening line: the server and its address. Its standard
/// output goes on to the terminal when `echo` says so, the line included.
pub(crate) fn start(cmd: &Cmd, echo: bool) -> Result<(Child, String), String> {
    let mut child = cmd
        .command()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("the server didn't start: {e}"))?;
    let stdout = child.stdout.take().ok_or("no standard output")?;
    let (said, heard) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if echo {
                println!("{line}");
            }
            if let Some(address) = listening(&line) {
                let _ = said.send(address.to_string());
            }
        }
    });
    let began = Instant::now();
    loop {
        if let Ok(address) = heard.recv_timeout(Duration::from_millis(50)) {
            return Ok((child, address));
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Err(format!("the server ended before it listened: {status}"));
        }
        if began.elapsed() > READY {
            stop(&mut child);
            return Err(format!("the server didn't listen within {READY:?}"));
        }
    }
}

/// The address in the server's listening line, if `line` is it.
pub fn listening(line: &str) -> Option<&str> {
    line.strip_prefix("tetera-server: listening on http://")
}

/// Stops `child` by its id, as a service manager does, then kills it if it hasn't stopped
/// within [`STOP`]: how it ended, if it could be waited for.
pub(crate) fn stop(child: &mut Child) -> Option<ExitStatus> {
    let _ = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    let began = Instant::now();
    while began.elapsed() < STOP {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    child.wait().ok()
}

/// The page at `address`, and each file it names: their paths and types, the page first.
fn check(address: &str) -> Result<Vec<(String, String)>, String> {
    let page = get(address, "/")?;
    page.expect("/", "text/html")?;
    let html = String::from_utf8_lossy(&page.body);
    let named = named(&html);
    if named.is_empty() {
        return Err(format!("the page names no file of the app:\n{html}"));
    }
    let mut files = vec![("/".to_string(), page.kind)];
    for path in named {
        let file = get(address, &path)?;
        file.expect(&path, expected(&path))?;
        files.push((path, file.kind));
    }
    Ok(files)
}

/// The files of the app's own that `html` names in a `src` or `href`, as paths from the root.
pub fn named(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    for attribute in ["src=\"", "href=\""] {
        for (at, _) in html.match_indices(attribute) {
            let value = &html[at + attribute.len()..];
            let Some(value) = value.split('"').next() else {
                continue;
            };
            let path = value.strip_prefix("./").or_else(|| value.strip_prefix('/'));
            if let Some(path) = path.filter(|p| p.starts_with("assets/")) {
                found.push(format!("/{path}"));
            }
        }
    }
    found
}

/// The type a file at `path` must be served as, by its extension.
pub fn expected(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("js" | "mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("png") => "image/png",
        _ => "",
    }
}

/// An answer: its status, its type and its body.
struct Answer {
    status: u16,
    kind: String,
    body: Vec<u8>,
}

impl Answer {
    fn expect(&self, path: &str, kind: &str) -> Result<(), String> {
        if self.status != 200 {
            return Err(format!("{path}: {}, not 200", self.status));
        }
        if !self.kind.starts_with(kind) {
            return Err(format!("{path}: `{}`, not `{kind}`", self.kind));
        }
        Ok(())
    }
}

/// `GET path` on `address`.
fn get(address: &str, path: &str) -> Result<Answer, String> {
    let mut stream = TcpStream::connect(address).map_err(|e| format!("{address}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .map_err(|e| e.to_string())?;
    let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .map_err(|e| format!("{path}: {e}"))?;
    parse_answer(&answer).ok_or_else(|| format!("{path}: no answer"))
}

/// A whole HTTP answer, read to its end.
fn parse_answer(answer: &[u8]) -> Option<Answer> {
    let split = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&answer[..split]);
    let mut lines = head.lines();
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let kind = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.trim().to_string())
        .unwrap_or_default();
    Some(Answer {
        status,
        kind,
        body: answer[split + 4..].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_options_are_read_and_a_wrong_one_refused() {
        let plain = parse(&[]).unwrap();
        assert_eq!(
            (plain.mode, plain.port, plain.config),
            (Mode::Serve, None, None)
        );
        let instrument = parse(&args(&["--config", "configs/instrument.toml"])).unwrap();
        assert_eq!(instrument.config, Some("configs/instrument.toml".into()));
        let dev = parse(&args(&["--dev", "--port", "8312"])).unwrap();
        assert_eq!((dev.mode, dev.port), (Mode::Dev, Some(8312)));
        assert_eq!(parse(&args(&["--smoke"])).unwrap().mode, Mode::Smoke);
        for (wrong, says) in [
            (&["--dev", "--smoke"][..], "one of"),
            (&["--smoke", "--dev"], "one of"),
            (&["--dev", "--dev"], "one of"),
            (&["--port"], "needs a value"),
            (&["--port", "eighty"], "eighty"),
            (&["--smoke", "--port", "8312"], "its own port"),
            (&["--config"], "needs a file"),
            (&["--smoke", "--config", "c.toml"], "of its own"),
            (&["--fast"], "--fast"),
        ] {
            let e = parse(&args(wrong)).unwrap_err();
            assert!(e.contains(says), "{wrong:?}: {e}");
        }
    }

    #[test]
    fn each_mode_builds_what_it_runs() {
        let root = Path::new("/w");
        let web = root.join("web");
        let shown = |cmds: Vec<Cmd>| {
            cmds.iter()
                .map(|c| format!("{} in {}", c.args.join(" "), c.dir.display()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(builds(root, Mode::Serve, false)),
            [
                "run build in /w/web",
                "build --locked --release -p tetera-server in /w"
            ]
        );
        assert_eq!(
            shown(builds(root, Mode::Smoke, true)),
            [
                "ci in /w/web",
                "run build in /w/web",
                "build --locked -p tetera-server in /w"
            ]
        );
        assert_eq!(
            shown(builds(root, Mode::Dev, false)),
            ["build --locked --release -p tetera-server in /w"],
            "Vite builds as it serves"
        );
        assert!(builds(root, Mode::Serve, true)[0].dir == web);
    }

    #[test]
    fn the_server_is_run_with_the_app_unless_vite_serves_it() {
        let root = Path::new("/w");
        let shipped = root.join("configs/tetera.toml");
        let serve = Options {
            mode: Mode::Serve,
            port: Some(8312),
            config: None,
        };
        assert_eq!(
            server(root, &serve, &shipped).to_string(),
            "/w/target/release/tetera-server --config /w/configs/tetera.toml --web /w/web/dist --port 8312"
        );
        let dev = Options {
            mode: Mode::Dev,
            port: None,
            config: None,
        };
        assert_eq!(
            server(root, &dev, &shipped).to_string(),
            "/w/target/release/tetera-server --config /w/configs/tetera.toml"
        );
        let smoke = Options {
            mode: Mode::Smoke,
            port: None,
            config: None,
        };
        assert_eq!(
            server(root, &smoke, Path::new("/tmp/s/tetera.toml")).to_string(),
            "/w/target/debug/tetera-server --config /tmp/s/tetera.toml --web /w/web/dist"
        );
        assert_eq!(
            vite(root).to_string(),
            "/w/web/node_modules/.bin/vite --port 8380 --strictPort"
        );
        assert_eq!(vite(root).dir, root.join("web"));
    }

    #[test]
    fn the_configuration_is_the_shipped_one_unless_named_from_where_xtask_runs() {
        let root = Path::new("/w");
        let mut opts = parse(&[]).unwrap();
        assert_eq!(
            config(root, &opts, Path::new("/w/web")),
            Path::new("/w/configs/tetera.toml")
        );
        opts.config = Some("configs/instrument.toml".into());
        assert_eq!(
            config(root, &opts, Path::new("/w")),
            Path::new("/w/configs/instrument.toml")
        );
        assert_eq!(
            config(root, &opts, Path::new("/w/web")),
            Path::new("/w/web/configs/instrument.toml"),
            "from where it runs"
        );
        opts.config = Some("/etc/tetera/tetera.toml".into());
        assert_eq!(
            config(root, &opts, Path::new("/w")),
            Path::new("/etc/tetera/tetera.toml")
        );
    }

    #[test]
    fn the_smoke_runs_configuration_is_its_own() {
        let text = smoke_config(Path::new("/w"), Path::new("/tmp/s"));
        for line in [
            "port = 0",
            "root = \"/tmp/s/data\"",
            "gpu = false",
            "sensor = \"small\"",
            "catalogue = \"/w/configs/objectives.toml\"",
            "dry_run = true",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
    }

    #[test]
    fn the_page_names_its_files_and_each_has_its_type() {
        let html = r##"<!doctype html><link rel="icon" href="data:,">
            <script type="module" crossorigin src="./assets/index-Bx1.js"></script>
            <link rel="stylesheet" crossorigin href="./assets/index-C2.css">
            <link rel="modulepreload" href="/assets/vue-D3.js">
            <a href="https://example.org/assets/x.js"></a><a href="#/">home</a>"##;
        assert_eq!(
            named(html),
            [
                "/assets/index-Bx1.js",
                "/assets/index-C2.css",
                "/assets/vue-D3.js"
            ]
        );
        assert_eq!(expected("/assets/a.js"), "text/javascript");
        assert_eq!(expected("/assets/a.css"), "text/css");
        assert_eq!(expected("/assets/a.mjs"), "text/javascript");
        assert_eq!(expected("/assets/a.svg"), "image/svg+xml");
        assert_eq!(expected("/assets/a.woff2"), "font/woff2");
        assert_eq!(expected("/assets/a.png"), "image/png");
        assert_eq!(expected("/assets/a.bin"), "");
        assert_eq!(
            listening("tetera-server: listening on http://127.0.0.1:40123"),
            Some("127.0.0.1:40123")
        );
        assert_eq!(listening("tetera-server: something else"), None);
    }

    #[test]
    fn an_answer_is_read_with_its_status_type_and_body() {
        let a = parse_answer(
            b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nContent-Type: text/css; charset=utf-8\r\n\r\n{}",
        )
        .unwrap();
        assert_eq!(
            (a.status, a.kind.as_str()),
            (200, "text/css; charset=utf-8")
        );
        assert_eq!(a.body, b"{}");
        assert!(a.expect("/a.css", "text/css").is_ok());
        assert!(
            a.expect("/a.js", "text/javascript")
                .unwrap_err()
                .contains("text/css")
        );
        let missing = parse_answer(b"HTTP/1.1 404 Not Found\r\n\r\nnot found").unwrap();
        assert!(missing.expect("/x", "").unwrap_err().contains("404"));
        assert!(parse_answer(b"HTTP/1.1 200").is_none(), "cut short");
    }
}
