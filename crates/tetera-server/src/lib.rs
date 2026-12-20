//! Tetera's server, L6 (plan §6.2): the binary that serves the instrument over HTTP. It reads
//! `configs/tetera.toml` ([`config`]), takes the command line's overrides, sets up logging,
//! makes the data roots, assembles the virtual instrument and serves its Things (through
//! `tetera-api`), and the built app when it is given one, until it is asked to stop, then
//! stops gracefully. Once it serves, it prints `tetera-server: listening on http://<address>`
//! on its standard output, so whoever asked for port 0 can read where it is (P4.01b). With
//! `--openapi` it prints its API's OpenAPI document instead, and exits without serving
//! (P4.03a).

pub mod config;

use clap::Parser;
use config::Config;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::task::Poll;
use tetera_api::{Instrument, ObjectivesConfig, Roots, SensorSize, SimulatorConfig};
use tetera_core::{Error, Result};
use tokio::net::TcpListener;

/// The command line.
#[derive(Debug, Clone, Default, Parser)]
#[command(
    name = "tetera-server",
    version,
    about = "Serves the Tetera instrument over HTTP."
)]
pub struct Cli {
    /// The configuration file; without one, `configs/tetera.toml` if it is there, else the
    /// defaults.
    #[arg(short, long)]
    pub config: Option<PathBuf>,
    /// The address to listen on, over the configuration's.
    #[arg(long)]
    pub address: Option<IpAddr>,
    /// The port to listen on, over the configuration's.
    #[arg(long)]
    pub port: Option<u16>,
    /// The data root, over the configuration's: `/var/lib/tetera` for the service.
    #[arg(long)]
    pub data_root: Option<PathBuf>,
    /// The built app's folder, over the configuration's `[web] root`: `web/dist`.
    #[arg(long, value_name = "FOLDER")]
    pub web: Option<PathBuf>,
    /// Checks the configuration, prints it with the overrides, and exits.
    #[arg(long)]
    pub check: bool,
    /// Prints the API's OpenAPI document, and exits without serving. The configuration
    /// isn't read: the document is the same on every computer.
    #[arg(long, conflicts_with = "check")]
    pub openapi: bool,
}

impl Cli {
    /// The configuration it asks for: the file's, with its overrides.
    pub fn config(&self) -> Result<Config> {
        let (mut config, _) = Config::find(self.config.as_deref())?;
        if let Some(address) = self.address {
            config.server.address = address;
        }
        if let Some(port) = self.port {
            config.server.port = port;
        }
        if let Some(root) = &self.data_root {
            config.move_data_root(root.clone());
        }
        if let Some(web) = &self.web {
            config.web.root = Some(web.clone());
        }
        Ok(config)
    }
}

/// Runs the server as `cli` asks, until a shutdown signal: its exit code.
pub fn run(cli: &Cli) -> ExitCode {
    if cli.openapi {
        return match openapi() {
            Ok(document) => {
                println!("{document}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("tetera-server: the OpenAPI document: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let config = match cli.config() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("tetera-server: {e}");
            return ExitCode::from(2);
        }
    };
    if cli.check {
        println!("{config:#?}");
        return ExitCode::SUCCESS;
    }
    // The settings (P1.20b), before logging starts: their log filter is the configuration's.
    let config = match with_settings(config) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("tetera-server: settings: {e}");
            return ExitCode::from(2);
        }
    };
    let logs = match tetera_log::init(&config.log) {
        // What a reset goes back to: the configuration's filter, as `RUST_LOG` would leave it.
        Ok(logs) => match &config.log_filter_configured {
            Some(configured) => {
                let rust_log = std::env::var("RUST_LOG").ok();
                let directives =
                    tetera_log::config::filter_directives(configured, rust_log.as_deref());
                logs.with_configured(directives)
            }
            None => logs,
        },
        Err(e) => {
            eprintln!("tetera-server: logging: {e}");
            return ExitCode::from(2);
        }
    };
    #[cfg(feature = "soak-leak")]
    leak();
    if let Some(from) = config.settings_migrated_from {
        tracing::info!(
            from,
            to = tetera_api::settings::VERSION,
            "the settings were migrated"
        );
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("tetera-server: the runtime won't start: {e}");
            return ExitCode::FAILURE;
        }
    };
    let address = SocketAddr::new(config.server.address, config.server.port);
    let served = runtime.block_on(async move {
        let listener = TcpListener::bind(address)
            .await
            .map_err(|e| Error::invalid_argument(format!("{address} can't be listened on: {e}")))?;
        serve(config, listener, tetera_api::shutdown_signal(), logs).await
    });
    match served {
        Ok(()) => {
            tracing::info!("stopped");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!(error = %e, "the server stopped on an error");
            eprintln!("tetera-server: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Leaks a mebibyte a second, written so it is resident, for the soak to catch (P1.21).
#[cfg(feature = "soak-leak")]
fn leak() {
    tracing::warn!("soak-leak: this build leaks a mebibyte a second, on purpose");
    std::thread::spawn(|| {
        loop {
            // Read by nothing, an allocation the compiler may remove: `black_box` keeps it.
            let leaked: &'static mut [u8] = Box::leak(vec![1u8; 1 << 20].into_boxed_slice());
            std::hint::black_box(leaked);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// Leaks a mebibyte of the previews' GPU's memory a second, for the soak to catch (P5.06b).
#[cfg(feature = "soak-leak-vram")]
/// `leak` leaks a mebibyte, or says why it can't: none when there's no GPU.
#[cfg(feature = "soak-leak-vram")]
fn leak_vram(leak: impl Fn() -> Option<std::result::Result<(), String>> + Send + 'static) {
    tracing::warn!(
        "soak-leak-vram: this build leaks a mebibyte of the GPU's memory a second, on purpose"
    );
    std::thread::spawn(move || {
        loop {
            match leak() {
                Some(Ok(())) => {}
                Some(Err(e)) => tracing::warn!(error = %e, "soak-leak-vram: no more to leak"),
                None => tracing::warn!("soak-leak-vram: the previews aren't on a GPU"),
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// The settings folder the configuration names: its data root's, which the settings never
/// move, so a setting that moves the data root is still found there.
pub fn settings_folder(config: &Config) -> std::path::PathBuf {
    config.data.root.join("settings")
}

/// `config` with the settings kept in its settings folder over it: the data and scratch
/// roots, and the log filter. An older settings file is migrated there.
pub fn with_settings(mut config: Config) -> Result<Config> {
    let (settings, from) = tetera_api::settings::migrate(&settings_folder(&config))?;
    config.settings_migrated_from = from;
    if let Some(filter) = settings.log.filter {
        config.log_filter_configured = Some(std::mem::replace(&mut config.log.filter, filter));
    }
    // A scratch root neither names stays the data root's, wherever that is.
    if let Some(scratch) = settings.data.scratch {
        config.data.scratch = Some(scratch);
    }
    if let Some(root) = settings.data.root {
        config.settings_folder = Some(settings_folder(&config));
        config.move_data_root(root);
    }
    Ok(config)
}

/// The API's OpenAPI document, as the server serves it at `/openapi.json`, made without serving
/// (P4.03a). Its Things are the virtual instrument's, on the CPU with the small sensor and the
/// shipped objectives, and its data root a folder of its own, removed after: so the document
/// is the same on every computer, and no extension installed on one adds its Things.
pub fn openapi() -> Result<String> {
    let folder =
        Folder::new(std::env::temp_dir().join(format!("tetera-openapi-{}", std::process::id())))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Error::internal(format!("the runtime won't start: {e}")))?;
    runtime.block_on(async {
        let simulator = SimulatorConfig {
            gpu: false,
            sensor: SensorSize::Small,
            ..SimulatorConfig::default()
        };
        let instrument = Instrument::new(&simulator, &ObjectivesConfig::default())?;
        let roots = Roots::make(folder.0.join("data"), folder.0.join("scratch"))?;
        let service = tetera_api::build(Arc::new(instrument), roots)?;
        Ok(service.openapi().to_string())
    })
}

/// What this server is built from, as its build script recorded it (P4.11c′): the commit and
/// its date, the repository, the crates built into it, and the notices they ask for.
pub fn build() -> tetera_api::about::Build {
    tetera_api::about::Build::recorded(
        env!("TETERA_COMMIT"),
        env!("TETERA_COMMITTED"),
        env!("CARGO_PKG_REPOSITORY"),
        include_str!(concat!(env!("OUT_DIR"), "/crates.json")),
        include_str!("../../../THIRD_PARTY_NOTICES.md"),
    )
}

/// A folder of `openapi`'s own, made empty, and removed when it drops.
struct Folder(PathBuf);

impl Folder {
    fn new(path: PathBuf) -> Result<Self> {
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)
            .map_err(|e| Error::internal(format!("{} can't be made: {e}", path.display())))?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Serves the instrument `config` describes on `listener` until `shutdown` completes: the
/// app's folder checked, the data roots made, the instrument assembled, its Things served with
/// `logs`, and the listening line printed; then stopped gracefully.
pub async fn serve(
    config: Config,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
    logs: tetera_log::LogHandle,
) -> Result<()> {
    let web = config
        .web
        .root
        .as_deref()
        .map(tetera_api::web::WebRoot::new)
        .transpose()?;
    let folder = config
        .settings_folder
        .clone()
        .unwrap_or_else(|| settings_folder(&config));
    // The Tucsen SDK's own files, kept with Tetera's settings (P5.03c″).
    let profile = folder.join("tucsen");
    let roots = Roots::make(config.data.root.clone(), config.data.scratch())?.with_settings(folder);
    let (camera, stage, simulator, objectives) = (
        config.camera.clone(),
        config.stage.clone(),
        config.simulator.clone(),
        config.objectives.clone(),
    );
    let instrument = tokio::task::spawn_blocking(move || {
        Instrument::open(&camera, &stage, &profile, &simulator, &objectives)
    })
    .await
    .map_err(|e| Error::internal(format!("the instrument's assembly failed: {e}")))??;
    #[cfg(feature = "soak-leak-vram")]
    {
        let previews = instrument.previews.clone();
        leak_vram(move || {
            let gpu = previews.cuda()?;
            Some(
                gpu.zeros::<u8>(1 << 20)
                    .map(std::mem::forget)
                    .map_err(|e| e.to_string()),
            )
        });
    }
    let compute = instrument.compute();
    let local = listener
        .local_addr()
        .map_err(|e| Error::internal(format!("the listener has no address: {e}")))?;
    tracing::info!(
        url = %format!("http://{local}"),
        app = %web.as_ref().map_or("none".into(), |w| w.path().display().to_string()),
        backend = %compute.backend,
        sensor = ?compute.sensor,
        devices = ?instrument.devices(),
        data = %roots.data.display(),
        "serving"
    );
    let power = tetera_api::power::Power::new(
        config.power.clone(),
        Arc::new(tetera_api::power::Spawn::default()),
    );
    let options = tetera_api::Options {
        jobs: config.jobs,
        logs,
        power,
        upload_limit: tetera_api::extensions::UPLOAD_LIMIT,
        extensions_vram_mib: tetera_api::EXTENSIONS_VRAM_MIB,
        python: config.python.python().map_err(Error::invalid_argument)?,
        web,
        build: build(),
        ..tetera_api::Options::default()
    };
    let service = tetera_api::build_from(Arc::new(instrument), roots, options)?;
    // The signals' handlers are installed when `shutdown` is first polled: polled once here,
    // a SIGTERM sent as soon as the listening line is read stops the server as asked, not by
    // the signal's default (P5.03a).
    let mut shutdown = Box::pin(shutdown);
    let asked = std::future::poll_fn(|cx| Poll::Ready(shutdown.as_mut().poll(cx).is_ready())).await;
    if asked {
        tracing::info!("asked to stop before serving");
        return Ok(());
    }
    // Its port bound, its Things built, its signals heard: a connection made from now waits
    // to be answered.
    println!("tetera-server: listening on http://{local}");
    service.serve(listener, shutdown).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tetera_api::SensorSize;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    /// `GET path` on `address`: the status line and the body.
    async fn get(address: SocketAddr, path: &str) -> (String, String) {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        let status = answer.lines().next().unwrap_or_default().to_string();
        let body = answer
            .split("\r\n\r\n")
            .nth(1)
            .unwrap_or_default()
            .to_string();
        (status, body)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn it_serves_on_a_port_the_system_picks_and_stops_when_asked() {
        let root = std::env::temp_dir().join(format!("tetera-server-test-{}", std::process::id()));
        let mut config = Config::default();
        config.data.root = root.clone();
        config.simulator.gpu = false;
        config.simulator.sensor = SensorSize::Tiny;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(serve(
            config,
            listener,
            async move {
                let _ = stopped.await;
            },
            tetera_log::LogHandle::detached(100, "info"),
        ));
        let (status, body) = get(address, "/system/version").await;
        assert!(status.contains("200"), "{status}");
        assert!(body.contains(env!("CARGO_PKG_VERSION")), "{body}");
        let (status, _) = get(address, "/simulation/").await;
        assert!(status.contains("200"), "{status}");
        let (status, _) = get(address, "/").await;
        assert!(
            status.contains("404"),
            "no app named, none served: {status}"
        );
        assert!(
            root.join("data").exists() || root.exists(),
            "the data root made"
        );
        assert!(root.join("scratch").is_dir(), "the scratch root made");
        stop.send(()).unwrap();
        let finished = tokio::time::timeout(std::time::Duration::from_secs(10), server)
            .await
            .expect("it stops within its grace period");
        finished.unwrap().unwrap();
        assert!(
            TcpStream::connect(address).await.is_err(),
            "the port let go"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_settings_take_their_roots_and_filter_at_start_and_an_older_file_is_migrated() {
        let root =
            std::env::temp_dir().join(format!("tetera-server-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut config = Config::default();
        config.data.root = root.join("configured");
        config.log.file = Some(tetera_log::FileConfig {
            dir: root.join("configured/logs"),
            ..tetera_log::FileConfig::default()
        });
        // No settings: the configuration, unchanged.
        let same = with_settings(config.clone()).unwrap();
        assert_eq!(same.data, config.data);
        assert_eq!(same.log.filter, config.log.filter);
        assert_eq!(same.settings_folder, None);
        assert_eq!(same.log_filter_configured, None);
        // Version 0's file: migrated, its old self kept, and taken.
        let folder = settings_folder(&config);
        std::fs::create_dir_all(&folder).unwrap();
        let moved_to = root.join("moved");
        std::fs::write(
            folder.join("settings.toml"),
            format!(
                "data_root = {:?}\nlog_filter = \"debug\"\n",
                moved_to.display().to_string()
            ),
        )
        .unwrap();
        let moved = with_settings(config.clone()).unwrap();
        assert_eq!(moved.settings_migrated_from, Some(0));
        assert_eq!(moved.data.root, moved_to);
        assert_eq!(moved.log.filter, "debug");
        // The configuration's filter kept, for the settings' reset to go back to (P4.11a).
        assert_eq!(
            moved.log_filter_configured.as_deref(),
            Some(config.log.filter.as_str())
        );
        assert_eq!(
            moved.settings_folder,
            Some(folder.clone()),
            "where they were found"
        );
        assert_eq!(
            moved.data.scratch(),
            moved_to.join("scratch"),
            "the data root's"
        );
        assert_eq!(
            moved.log.file.as_ref().map(|f| f.dir.clone()),
            Some(moved_to.join("logs")),
            "the log's files with it"
        );
        let now = std::fs::read_to_string(folder.join("settings.toml")).unwrap();
        assert!(now.starts_with("version = 1"), "{now}");
        assert!(folder.join("settings.toml.v0").is_file());
        // Read again, the same, not migrated again; a newer version's refused.
        let again = with_settings(config.clone()).unwrap();
        assert_eq!(again.settings_migrated_from, None);
        assert_eq!(
            Config {
                settings_migrated_from: Some(0),
                ..again
            },
            moved
        );
        std::fs::write(folder.join("settings.toml"), "version = 9\n").unwrap();
        let e = with_settings(config).unwrap_err();
        assert!(e.to_string().contains("newer Tetera"), "{e}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_command_line_overrides_the_configuration() {
        let cli = Cli::try_parse_from([
            "tetera-server",
            "--config",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../configs/tetera.toml"),
            "--port",
            "9100",
            "--address",
            "0.0.0.0",
            "--data-root",
            "/var/lib/tetera",
            "--web",
            "web/dist",
        ])
        .unwrap();
        let config = cli.config().unwrap();
        assert_eq!(config.web.root, Some(PathBuf::from("web/dist")));
        assert_eq!(config.server.port, 9100);
        assert_eq!(config.server.address.to_string(), "0.0.0.0");
        assert_eq!(config.data.root, PathBuf::from("/var/lib/tetera"));
        assert_eq!(
            config.data.scratch(),
            PathBuf::from("/var/lib/tetera/scratch")
        );
        assert!(Cli::try_parse_from(["tetera-server", "--port", "port"]).is_err());
        let missing = Cli {
            config: Some("/nowhere.toml".into()),
            ..Cli::default()
        };
        assert!(missing.config().is_err(), "a configuration that won't open");
    }
}
