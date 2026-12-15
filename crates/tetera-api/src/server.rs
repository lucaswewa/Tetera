//! The server: the instrument's Things on teta-wot, with its OpenAPI document and its
//! interactive docs, and Tetera's own routes (`media`, and `extensions`' upload), served until
//! a shutdown signal, then shut down gracefully. Its services: the instrument, the roots, the
//! job service, the dataset store, and the installed extensions.

use crate::autofocus::AutofocusThing;
use crate::calibration::{Calibration, CalibrationThing};
use crate::camera::CameraThing;
use crate::capture::CaptureThing;
use crate::datasets::DatasetsThing;
use crate::illumination::IlluminationThing;
use crate::instrument::Instrument;
use crate::jobs::{JobsOptions, JobsThing};
use crate::objective::ObjectiveThing;
use crate::power::{Power, PowerOptions, Refuse};
use crate::preview::PreviewThing;
use crate::scan::ScanThing;
use crate::simulation::Simulation;
use crate::stage::StageThing;
use crate::system::System;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use teta_wot::http::axum::Router;
use teta_wot::server::ThingServer;
use tetera_core::{Error, Result};
use tetera_ext::Extensions;
use tetera_jobs::JobService;
use tetera_store::Store;
use tokio::net::TcpListener;

pub use teta_wot::server::shutdown_signal;

/// Where Tetera keeps its data and its scratch files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    /// Datasets and settings: `./.tetera/` in development, `/var/lib/tetera/` for the
    /// service.
    pub data: PathBuf,
    /// Raw frame logs and other scratch.
    pub scratch: PathBuf,
    /// The settings folder: the data root's, unless the server keeps it elsewhere.
    settings: PathBuf,
}

impl Roots {
    /// The roots, made if missing.
    pub fn make(data: PathBuf, scratch: PathBuf) -> Result<Self> {
        for dir in [&data, &scratch] {
            std::fs::create_dir_all(dir).map_err(|e| {
                Error::invalid_argument(format!("{} can't be made: {e}", dir.display()))
            })?;
        }
        let settings = data.join("settings");
        Ok(Self {
            data,
            scratch,
            settings,
        })
    }

    /// The same roots, their settings kept in `folder` (P1.20b): where the configuration's
    /// data root keeps them, when a setting has moved the data root.
    pub fn with_settings(self, folder: PathBuf) -> Self {
        Self {
            settings: folder,
            ..self
        }
    }

    /// Where the settings are kept: Tetera's, and the Things'.
    pub fn settings(&self) -> PathBuf {
        self.settings.clone()
    }
}

/// How long the server waits for invocations and requests to finish when it shuts down.
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// The instrument's Things, ready to serve.
pub struct Service {
    server: ThingServer,
    jobs: Arc<JobService>,
    store: Arc<Store>,
    extensions: Arc<Extensions>,
}

impl std::fmt::Debug for Service {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Service").finish_non_exhaustive()
    }
}

/// The API's title, in its OpenAPI document.
pub const API_TITLE: &str = "Tetera";

/// The API's version, in its OpenAPI document: the workspace's. The app records the one its
/// types were made from (P4.03a).
pub const API_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The camera Thing's name.
pub const CAMERA: &str = "camera";

/// The names the Things are served under.
pub const THINGS: [&str; 22] = [
    "system",
    "simulation",
    CAMERA,
    "stage",
    "objective",
    "illumination",
    "preview",
    "jobs",
    "capture",
    "datasets",
    "autofocus",
    "scan",
    "calibration",
    "pipeline",
    "status",
    "logs",
    "settings",
    "power",
    "extensions",
    "workflows",
    "workspace",
    "reports",
];

/// The server for `instrument`, its settings under `roots`, its jobs as `JobsOptions`' defaults.
pub fn build(instrument: Arc<Instrument>, roots: Roots) -> Result<Service> {
    build_with(instrument, roots, &JobsOptions::default())
}

/// The jobs' history and the datasets' index, in the data root (ADR-0021).
pub const DATABASE: &str = tetera_store::store::DATABASE;

/// The server for `instrument`, its settings under `roots`, its job service as `jobs` says,
/// the rest as [`Options`]' defaults.
pub fn build_with(
    instrument: Arc<Instrument>,
    roots: Roots,
    jobs: &JobsOptions,
) -> Result<Service> {
    build_from(
        instrument,
        roots,
        Options {
            jobs: *jobs,
            ..Options::default()
        },
    )
}

/// What a server is built with, besides its instrument and its roots.
#[derive(Debug)]
pub struct Options {
    /// The job service's options.
    pub jobs: JobsOptions,
    /// The logs, which the `logs` Thing serves and the `settings` Thing's log filter changes
    /// (P1.20b).
    pub logs: tetera_log::LogHandle,
    /// The power actions (P1.20c, ADR-0024).
    pub power: Power,
    /// The largest package `POST /extensions/packages` takes, in bytes (P2.01c).
    pub upload_limit: u64,
    /// The VRAM the extensions share, MiB, on the GPU (P2.03b).
    pub extensions_vram_mib: u64,
    /// How Python extensions are installed and run (P2.04e).
    pub python: tetera_ext::worker::Python,
    /// How long a cancelled workflow has to stop before its job's log says that it goes on
    /// (P2.06a″).
    pub workflow_grace: Duration,
    /// What deep zoom may keep: decoded blocks in memory, tiles on the scratch disk (P3.03a′).
    pub zoom: crate::zoom::cache::ZoomLimits,
    /// The built app, served at `/` (P4.01b); none, and `/` answers 404.
    pub web: Option<crate::web::WebRoot>,
    /// What `POST /api/v1/uploads` takes, and how long it keeps it (P4.08c).
    pub uploads: crate::uploads::UploadOptions,
    /// What the server is built from, which the `system` Thing and the licences' route say
    /// (P4.11c′).
    pub build: crate::about::Build,
}

/// The VRAM the extensions share by default, MiB (P2.03b): 1,024 since P3.06b, as a depth map
/// of a full frame of the MIChrome 20 on the GPU holds 857 MiB.
pub const EXTENSIONS_VRAM_MIB: u64 = 1_024;

impl Default for Options {
    /// The jobs' defaults; a ring of its own for the logs, its filter `info`; power actions
    /// that refuse every command, as only the server binary acts; and uploads of at most
    /// [`UPLOAD_LIMIT`](crate::extensions::UPLOAD_LIMIT); the extensions' VRAM,
    /// [`EXTENSIONS_VRAM_MIB`].
    fn default() -> Self {
        Self {
            jobs: JobsOptions::default(),
            logs: tetera_log::LogHandle::detached(1_000, "info"),
            power: Power::new(PowerOptions::default(), Arc::new(Refuse)),
            upload_limit: crate::extensions::UPLOAD_LIMIT,
            extensions_vram_mib: EXTENSIONS_VRAM_MIB,
            python: tetera_ext::worker::Python::default(),
            workflow_grace: tetera_ext::workflows::GRACE,
            zoom: crate::zoom::cache::ZoomLimits::default(),
            web: None,
            uploads: crate::uploads::UploadOptions::default(),
            build: crate::about::Build::default(),
        }
    }
}

/// The GPU the extensions are lent, their budget `mib` from the GPU's budgets, reserved at the
/// instrument's first server and kept: or why none (P2.03b).
#[cfg(feature = "cuda")]
pub(crate) fn extensions_gpu(instrument: &Instrument, mib: u64) -> tetera_ext::Lent {
    let mut kept = instrument
        .extensions_gpu
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(gpu) = kept.as_ref() {
        return Ok(gpu.clone());
    }
    let backend = instrument
        .previews
        .cuda()
        .ok_or_else(|| instrument.previews.why().to_owned())?;
    let budgets = instrument
        .budgets
        .as_ref()
        .ok_or("the GPU's memory isn't shared out")?;
    let budget = budgets
        .reserve("extensions", mib << 20)
        .map_err(|e| format!("their VRAM budget can't be reserved: {}", e.message()))?;
    let gpu = tetera_ext::HostGpu::new(backend.clone(), budget);
    *kept = Some(gpu.clone());
    Ok(gpu)
}

/// The stock nodes' registry for `instrument`: without a GPU, it says why, so that a node on the
/// GPU alone is unavailable, and the catalogue says why (P2.03c).
fn stock_registry(instrument: &Instrument) -> tetera_pipeline::Registry {
    let mut registry = tetera_pipeline::Registry::stock();
    if instrument.previews.kind() == tetera_compute::BackendKind::Cpu {
        registry.without_gpu(instrument.previews.why());
    }
    registry
}

/// No GPU is lent without CUDA.
#[cfg(not(feature = "cuda"))]
pub(crate) fn extensions_gpu(_: &Instrument, _: u64) -> tetera_ext::Lent {
    Err("this build has no `cuda` feature".into())
}

/// The server for `instrument`, its settings under `roots`, built with `options`: its job
/// service's history in the data root's `tetera.db`, its compute jobs sharing the GPU's
/// budgets; its datasets in the data root, those a crash left half-written removed.
pub fn build_from(instrument: Arc<Instrument>, roots: Roots, options: Options) -> Result<Service> {
    let Options {
        jobs,
        logs,
        power,
        upload_limit,
        extensions_vram_mib,
        python,
        workflow_grace,
        zoom,
        web,
        uploads,
        build,
    } = options;
    let jobs = &jobs;
    let budget = instrument.budgets.as_ref().and_then(|b| {
        b.reserve("compute jobs", jobs.vram_mib << 20)
            .inspect_err(|e| tracing::warn!("compute jobs get no VRAM budget: {e}"))
            .ok()
    });
    let service = Arc::new(JobService::open(
        &roots.data.join(DATABASE),
        jobs.config(),
        budget,
    )?);
    let store = Arc::new(Store::open(&roots.data)?);
    let calibration = Arc::new(Calibration::open(&roots.data)?);
    instrument.attach_calibration(calibration.clone());
    let recipes = Arc::new(tetera_store::Recipes::open(&roots.data.join(DATABASE))?);
    instrument.attach_recipes(recipes.clone());
    let templates = Arc::new(tetera_store::Templates::open(&roots.data.join(DATABASE))?);
    let mut extensions = Extensions::open(&roots.data.join(tetera_ext::installed::FOLDER))?;
    extensions.set_python(python);
    // The GPU, for those with the `gpu` permission, under a budget of their own (P2.03b).
    match extensions_gpu(&instrument, extensions_vram_mib) {
        Ok(gpu) => {
            tracing::info!("extensions: the GPU lent, with {extensions_vram_mib} MiB of VRAM");
            extensions.lend_gpu(Ok(gpu));
        }
        Err(why) => {
            tracing::info!("extensions: no GPU lent: {why}");
            extensions.lend_gpu(Err(why));
        }
    }
    // Each Rust extension the plan loads, its library checked; those that fail are failed in
    // the plan, and the status says so (P2.02a).
    extensions.load();
    // Their workflows, before their nodes: one refused for a workflow gives no node (P2.06a″).
    extensions.register_workflows();
    // One registry, the stock nodes and the loaded extensions', for the `pipeline` Thing, its
    // batches and the previews (P2.03a).
    let mut registry = stock_registry(&instrument);
    extensions.register_nodes(&mut registry);
    let registry = Arc::new(registry);
    instrument.attach_registry(registry.clone());
    let extensions = Arc::new(extensions);
    let packages = crate::extensions::routes(extensions.clone(), upload_limit);
    // Files staged for an import, in the scratch root (P4.08c).
    let uploads = Arc::new(crate::uploads::Uploads::open(&roots.scratch, uploads)?);
    let staging = crate::uploads::routes(uploads.clone());
    let preview = Arc::new(PreviewThing::default());
    let media = crate::media::routes(
        instrument.clone(),
        preview.clone(),
        store.clone(),
        logs.clone(),
    );
    // Frames to look at are developed on the CPU, so that none takes the GPU's memory from a
    // scan or a batch (P4.08b).
    let developer = crate::zoom::Developer {
        calibration: calibration.clone(),
        registry: registry.clone(),
        compute: Arc::new(tetera_compute::Compute::cpu_only()?),
    };
    // The same for the workspace's measurements (P4.10a).
    let developing = Arc::new(developer.clone());
    let zoom = crate::zoom::routes(store.clone(), developer, &roots.scratch, zoom)?;
    let volumes = crate::volume::routes(store.clone());
    let reports = crate::reports::routes(store.clone());
    let build = Arc::new(build);
    let about = crate::about::routes(build.clone(), web.clone());
    let web = web.map_or_else(Router::new, crate::web::routes);
    let server = ThingServer::builder()
        .api_info(API_TITLE, API_VERSION)
        .settings_folder(roots.settings())
        .shutdown_grace(SHUTDOWN_GRACE)
        .service(instrument)
        .service(Arc::new(roots))
        .service(build)
        .service(service.clone())
        .service(store.clone())
        .service(calibration)
        .service(recipes)
        .service(templates)
        .service(Arc::new(logs))
        .service(Arc::new(power))
        .service(extensions.clone())
        .service(uploads)
        .service(registry)
        .service(developing)
        .thing(THINGS[0], System::default())
        .thing(THINGS[1], Simulation::default())
        .thing(THINGS[2], CameraThing::default())
        .thing(THINGS[3], StageThing::default())
        .thing(THINGS[4], ObjectiveThing::default())
        .thing(THINGS[5], IlluminationThing::default())
        .thing_arc(THINGS[6], preview)
        .thing(THINGS[7], JobsThing::default())
        .thing(THINGS[8], CaptureThing::default())
        .thing(THINGS[9], DatasetsThing::default())
        .thing(THINGS[10], AutofocusThing::default())
        .thing(THINGS[11], ScanThing::default())
        .thing(THINGS[12], CalibrationThing::default())
        .thing(THINGS[13], crate::pipeline::PipelineThing::default())
        .thing(THINGS[14], crate::status::StatusThing::default())
        .thing(THINGS[15], crate::logs::LogsThing::default())
        .thing(THINGS[16], crate::settings::SettingsThing::default())
        .thing(THINGS[17], crate::power::PowerThing::default())
        .thing(THINGS[18], crate::extensions::ExtensionsThing::default())
        .thing(
            THINGS[19],
            crate::workflows::WorkflowsThing::new(workflow_grace),
        )
        .thing(THINGS[20], crate::workspace::WorkspaceThing::default())
        .thing(THINGS[21], crate::reports::thing::ReportsThing::default())
        .merge(media)
        .merge(zoom)
        .merge(volumes)
        .merge(reports)
        .merge(packages)
        .merge(staging)
        .merge(about)
        .merge(web)
        .build()
        .map_err(|e| Error::internal(format!("the server won't build: {e}")))?;
    Ok(Service {
        server,
        jobs: service,
        store,
        extensions,
    })
}

impl Service {
    /// The job service, for the work that submits jobs.
    pub fn jobs(&self) -> &Arc<JobService> {
        &self.jobs
    }

    /// The dataset store.
    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// The OpenAPI document `/openapi.json` serves, made without serving: the Things' paths
    /// and schemas, which the app's types are generated from (P4.03a). The routes merged in
    /// beside the Things', the media's among them, aren't in it.
    pub fn openapi(&self) -> serde_json::Value {
        let options = teta_wot::server::HttpOptions {
            api_title: API_TITLE.into(),
            api_version: API_VERSION.into(),
            ..teta_wot::server::HttpOptions::default()
        };
        teta_wot::server::openapi(self.server.runtime(), &options)
    }

    /// Starts the Things and serves on `listener` until `shutdown` completes, then shuts down
    /// gracefully: unfinished invocations are cancelled, and the Things stopped.
    pub async fn serve(
        self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<()> {
        let served = self
            .server
            .serve_with(listener, shutdown)
            .await
            .map_err(|e| Error::internal(format!("the server failed: {e}")));
        // However it stopped, no worker is left (P2.04e).
        let extensions = self.extensions;
        let _ = tokio::task::spawn_blocking(move || extensions.stop_workers()).await;
        served
    }

    /// The server itself, for teta-wot's in-process test client.
    #[cfg(test)]
    pub(crate) fn into_inner(self) -> ThingServer {
        self.server
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::tests::instrument;

    /// The sample Python extension's package.
    fn sample() -> Vec<u8> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../extensions/samples/python/ext-py-threshold");
        let mut writer = tetera_ext::Writer::new();
        for name in ["manifest.toml", "pyproject.toml", "uv.lock", "threshold.py"] {
            let bytes = std::fs::read(folder.join(name)).unwrap();
            writer.file(name, &bytes).unwrap();
        }
        writer.finish().unwrap()
    }

    #[test]
    fn no_worker_is_left_when_the_server_stops() {
        if std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1") {
            let scratch = crate::tests::Scratch::new();
            let roots = || Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
            let folder = roots().data.join(tetera_ext::installed::FOLDER);
            let package = std::io::Cursor::new(sample());
            Extensions::open(&folder).unwrap().install(package).unwrap();

            let options = Options {
                python: tetera_ext::worker::Python {
                    call_limit: std::time::Duration::from_secs(7),
                    ..tetera_ext::worker::Python::default()
                },
                ..Options::default()
            };
            let service = build_from(Arc::new(instrument()), roots(), options).unwrap();
            let image = tetera_ext::Data::U8 {
                width: 2,
                height: 1,
                channels: 1,
                samples: vec![1, 200],
            };
            let worker = service.extensions.python()[0].clone();
            let made = worker.run("samples.threshold", serde_json::json!({}), &[image]);
            assert_eq!(made.unwrap().len(), 2);
            let pid = service.extensions.workers()[0].pid.unwrap();
            let process = std::path::Path::new("/proc").join(pid.to_string());
            assert!(process.exists());

            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                service.serve(listener, async {}).await.unwrap();
            });
            assert!(!process.exists(), "{pid} still runs");
        } else {
            eprintln!("skipped: set TETERA_PYTHON=1 to run Python tests");
        }
    }

    #[test]
    fn without_a_gpu_the_extensions_are_lent_none_and_told_why() {
        let instrument = instrument();
        let why = extensions_gpu(&instrument, EXTENSIONS_VRAM_MIB).unwrap_err();
        let expected = if cfg!(feature = "cuda") {
            instrument.previews.why().to_owned()
        } else {
            "this build has no `cuda` feature".to_owned()
        };
        assert_eq!(why, expected);
        assert!(!why.is_empty());
    }

    #[test]
    fn without_a_gpu_a_node_on_the_gpu_alone_is_unavailable_saying_why() {
        let instrument = instrument();
        let mut gpu_alone = tetera_pipeline::Descriptor::new("test.gpu", 1, "on the GPU").on_cuda();
        gpu_alone.backends.cpu = false;
        let registry = stock_registry(&instrument);
        assert_eq!(
            registry.unavailable(&gpu_alone),
            Some(format!(
                "it runs on the GPU alone, and there is none: {}",
                instrument.previews.why()
            ))
        );
        let on_both = tetera_pipeline::Descriptor::new("test.both", 1, "on both").on_cuda();
        assert_eq!(registry.unavailable(&on_both), None, "it runs on the CPU");
    }

    #[test]
    #[cfg(feature = "cuda")]
    fn on_the_gpu_the_extensions_are_lent_it_under_a_budget_of_their_own() {
        if !tetera_compute::select::cuda_tests_enabled() {
            eprintln!("skipped: set TETERA_CUDA=1 to run CUDA tests");
            return;
        }
        let instrument = Instrument::new(
            &crate::SimulatorConfig {
                sensor: crate::SensorSize::Tiny,
                clock_rate: 10.0,
                vram_mib: 64,
                ..crate::SimulatorConfig::default()
            },
            &crate::ObjectivesConfig::default(),
        )
        .unwrap();
        let budgets = instrument.budgets.clone().expect("the GPU's budgets");
        let before = budgets.reserved();
        let why = extensions_gpu(&instrument, 1 << 30).unwrap_err();
        assert!(
            why.starts_with("their VRAM budget can't be reserved: "),
            "{why}"
        );
        assert_eq!(budgets.reserved(), before, "nothing reserved");
        let gpu = extensions_gpu(&instrument, 128).unwrap();
        assert_eq!(gpu.budget().user(), "extensions");
        assert_eq!(gpu.budget().limit(), 128 << 20);
        assert_eq!(budgets.reserved(), before + (128 << 20));
        drop(gpu);
        // A second server's start: the budget kept, not reserved twice.
        let again = extensions_gpu(&instrument, 256).unwrap();
        assert_eq!(again.budget().limit(), 128 << 20, "the first start's");
        assert_eq!(budgets.reserved(), before + (128 << 20));
    }
}
