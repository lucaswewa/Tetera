//! The store (ADR-0021): projects of datasets under the data root, with their index in its
//! `tetera.db`. A dataset is written through a [`DatasetWriter`], and listed once it is
//! finished; one dropped unfinished, or left by a crash, leaves nothing behind. A result
//! (P1.19a) is a dataset in its source's folder's `results/`, listed with its source and
//! deleted with it.

use crate::artifact::{
    ARTIFACTS, ArtifactInfo, ArtifactWriter, MadeArtifact, Maker, NewArtifact, PyramidReader,
    VolumeReader,
};
use crate::change::{Change, What};
use crate::dataset::{
    self, About, DatasetReader, DatasetSpec, Derivation, FrameInfo, IMAGE, METADATA, Metadata,
    Samples, THUMBNAIL,
};
use crate::index::{DatasetInfo, FileInfo, Index, Project, ResultOf};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tetera_core::{Error, Frame, Result, UtcTime};
use zarrs::array::Array;
use zarrs::filesystem::FilesystemStore;

/// The index's file in the data root, shared with the jobs' history.
pub const DATABASE: &str = "tetera.db";
/// The projects' folder in the data root.
pub const PROJECTS: &str = "projects";
/// The results' folder in a dataset's.
pub const RESULTS: &str = "results";

pub(crate) struct Shared {
    pub(crate) root: PathBuf,
    index: Mutex<Index>,
    /// Who is told of each change (P4.08a).
    pub(crate) listeners: Mutex<Vec<Sender<Change>>>,
    /// Held while the user's annotations are saved or deleted (P4.10a).
    pub(crate) annotating: Mutex<()>,
}

impl Shared {
    pub(crate) fn index(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Removes dataset `info`'s folder and its place in the index, its results' with it.
    fn remove(&self, info: &DatasetInfo) -> Result<()> {
        // Their folders are in its own, and go with it. The index's lock is let go before
        // each is taken off.
        let results = self.index().results(&info.id, true)?;
        for result in results {
            self.index().remove_dataset(&result.id)?;
        }
        let dir = self.root.join(&info.path);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| Error::internal(format!("{}: {e}", dir.display())))?;
        }
        self.index().remove_dataset(&info.id)
    }

    /// Removes artifact `id`'s folder, `dir`, and its place in the index.
    pub(crate) fn remove_artifact(&self, id: &str, dir: &Path) -> Result<()> {
        if dir.exists() {
            std::fs::remove_dir_all(dir)
                .map_err(|e| Error::internal(format!("{}: {e}", dir.display())))?;
        }
        // The artifacts' folder too, if it was the only one.
        if let Some(parent) = dir.parent() {
            let _ = std::fs::remove_dir(parent);
        }
        self.index().remove_artifact(id)
    }
}

/// The store.
pub struct Store {
    pub(crate) shared: Arc<Shared>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("root", &self.shared.root)
            .finish_non_exhaustive()
    }
}

/// Whether `name` makes a project's folder: 1 to 64 letters, digits, spaces, dots, dashes or
/// underscores, not beginning with a dot or a space.
pub(crate) fn check_name(name: &str) -> Result<()> {
    let fine = (1..=64).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c))
        && !name.starts_with(['.', ' '])
        && !name.ends_with(' ');
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_argument(format!(
            "a project's name, {name:?}: 1 to 64 letters, digits, spaces, dots, dashes or underscores, beginning with neither a dot nor a space"
        )))
    }
}

impl Store {
    /// The store under the data root `root`: the datasets abandoned while they were written,
    /// by a crash, removed, and a project's renaming cut short by one finished (P4.08a).
    pub fn open(root: &Path) -> Result<Self> {
        std::fs::create_dir_all(root.join(PROJECTS))
            .map_err(|e| Error::internal(format!("{}: {e}", root.display())))?;
        let shared = Arc::new(Shared {
            root: root.to_path_buf(),
            index: Mutex::new(Index::open(&root.join(DATABASE))?),
            listeners: Mutex::default(),
            annotating: Mutex::default(),
        });
        // First, as what is abandoned is found by its path.
        shared.finish_renaming()?;
        let abandoned = shared.index().writing()?;
        for info in &abandoned {
            shared.remove(info)?;
        }
        tracing::debug!(
            abandoned = abandoned.len(),
            "datasets left unfinished removed"
        );
        let left = shared.index().writing_artifacts()?;
        for (id, dataset) in left {
            let dir = root.join(dataset).join(ARTIFACTS).join(&id);
            shared.remove_artifact(&id, &dir)?;
        }
        Ok(Self { shared })
    }

    /// The data root.
    pub fn root(&self) -> &Path {
        &self.shared.root
    }

    /// A new project named `name`, and its folder.
    pub fn create_project(&self, name: &str) -> Result<Project> {
        check_name(name)?;
        let project = Project {
            id: uuid::Uuid::now_v7().to_string(),
            name: name.to_string(),
            created: UtcTime::now(),
            datasets: 0,
        };
        self.shared.index().add_project(&project)?;
        let dir = self.shared.root.join(PROJECTS).join(name);
        std::fs::create_dir_all(&dir)
            .map_err(|e| Error::internal(format!("{}: {e}", dir.display())))?;
        self.shared.tell(&Change::of_project(What::Made, name));
        Ok(project)
    }

    /// Every project, by name.
    pub fn projects(&self) -> Result<Vec<Project>> {
        self.shared.index().projects()
    }

    /// The project named `name`.
    pub fn project(&self, name: &str) -> Result<Project> {
        self.shared.index().project(name)
    }

    /// Project `project`'s datasets, the newest first: those complete.
    pub fn datasets(&self, project: &str) -> Result<Vec<DatasetInfo>> {
        let index = self.shared.index();
        index.project(project)?;
        index.datasets(project)
    }

    /// Dataset `id`, complete.
    pub fn dataset(&self, id: &str) -> Result<DatasetInfo> {
        let info = self.shared.index().dataset(id)?;
        if !info.complete {
            return Err(Error::busy(format!("dataset {id} is being written")));
        }
        Ok(info)
    }

    /// Dataset `id`'s files.
    pub fn files(&self, id: &str) -> Result<Vec<FileInfo>> {
        self.dataset(id)?;
        self.shared.index().files(id)
    }

    /// Dataset `id`, read back.
    pub fn read(&self, id: &str) -> Result<DatasetReader> {
        let info = self.dataset(id)?;
        DatasetReader::open(&self.shared.root.join(info.path))
    }

    /// What dataset `id` holds and came from, without each frame's metadata, which may be of
    /// thousands (P4.08a).
    pub fn about(&self, id: &str) -> Result<About> {
        let info = self.dataset(id)?;
        dataset::read_json(&self.shared.root.join(info.path))
    }

    /// Dataset `id`'s frames from `from`, at most `count` of them, each with what is recorded of
    /// it; none past the last (P4.08a).
    pub fn frames(&self, id: &str, from: u64, count: usize) -> Result<Vec<FrameInfo>> {
        let info = self.dataset(id)?;
        let metadata: Metadata = dataset::read_json(&self.shared.root.join(info.path))?;
        Ok(metadata.page(from, count))
    }

    /// Dataset `id`'s JPEG thumbnail.
    pub fn thumbnail(&self, id: &str) -> Result<Vec<u8>> {
        let info = self.dataset(id)?;
        let path = self.shared.root.join(info.path).join(THUMBNAIL);
        std::fs::read(&path).map_err(|e| Error::not_found(format!("{}: {e}", path.display())))
    }

    /// Deletes dataset `id`: its folder, and its place in the index; its results with it.
    pub fn delete(&self, id: &str) -> Result<()> {
        let info = self.dataset(id)?;
        self.shared.remove(&info)?;
        self.shared.tell(&Change::of(What::Deleted, &info));
        Ok(())
    }

    /// Exports dataset `id`, or a result, as `format` into its folder's `exports/`, listed with
    /// its files (P1.19c): the file. A TIFF or PNG is of `frame`, 0 when not given; an
    /// OME-TIFF holds every frame. `step(done, message)` is called as it goes: an error from it
    /// stops the export, which leaves nothing. Exporting again replaces the file.
    pub fn export(
        &self,
        id: &str,
        format: crate::export::ExportFormat,
        frame: Option<u64>,
        step: &mut dyn FnMut(f64, &str) -> Result<()>,
    ) -> Result<FileInfo> {
        let info = self.dataset(id)?;
        let dir = self.shared.root.join(&info.path);
        let reader = DatasetReader::open(&dir)?;
        let file = crate::export::export(
            &reader,
            &dir.join(crate::export::EXPORTS),
            format,
            frame,
            step,
        )?;
        self.shared.index().add_file(id, &file)?;
        self.shared.tell_files(id);
        Ok(file)
    }

    /// Imports the PNG, TIFF or JPEG at `file`, whose name was `original`, into project
    /// `project` as a dataset named `name`, of kind `import` (P4.08c): the dataset, finished.
    /// A TIFF's pages are its frames. `step(done, message)` is called before each frame: an
    /// error from it, or a frame that can't be read, stops the import, which leaves nothing.
    /// Why the picture can't be read is said of `original`, never of `file`'s path.
    pub fn import(
        &self,
        project: &str,
        file: &Path,
        name: &str,
        original: &str,
        step: &mut dyn FnMut(f64, &str) -> Result<()>,
    ) -> Result<DatasetInfo> {
        let named = |e| crate::import::named(e, file, original);
        let mut picture = crate::import::Picture::open(file).map_err(named)?;
        let frames = picture.frames();
        let mut writer = self.create_dataset(project, picture.spec(name, original))?;
        for i in 0..frames {
            step(
                i as f64 / frames as f64,
                &format!("frame {} of {frames}", i + 1),
            )?;
            let meta = tetera_core::frame::meta::FrameMeta {
                seq: i,
                ..Default::default()
            };
            writer.append_samples(picture.frame(i).map_err(named)?, meta)?;
        }
        writer.finish()
    }

    /// Exports dataset `id`, or a result, as a file named `name` that `write` writes, into its
    /// folder's `exports/`, listed with its files (P3.03b): the file. `write` is given the path
    /// to write to, and says its bytes; the file is named once it is whole, and an error from
    /// `write` leaves nothing. Exporting again replaces the file.
    pub fn export_as(
        &self,
        id: &str,
        name: &str,
        write: &mut dyn FnMut(&Path) -> Result<u64>,
    ) -> Result<FileInfo> {
        let info = self.dataset(id)?;
        let dir = self.shared.root.join(&info.path);
        let file = crate::export::written(&dir.join(crate::export::EXPORTS), name, write)?;
        self.shared.index().add_file(id, &file)?;
        self.shared.tell_files(id);
        Ok(file)
    }

    /// The path on disk of dataset `id`'s file `path`, as its files list it, or a file in an
    /// OME-Zarr folder that they list: refused for any other path, and for a folder.
    pub fn file_path(&self, id: &str, path: &str) -> Result<PathBuf> {
        let info = self.dataset(id)?;
        let listed = self.shared.index().files(id)?;
        let within = |folder: &FileInfo| {
            let rest = path.strip_prefix(&folder.path);
            folder.kind == "ome-zarr" && rest.is_some_and(|r| r.starts_with('/'))
        };
        let plain = |c| matches!(c, Component::Normal(_));
        if !Path::new(path).components().all(plain)
            || !listed.iter().any(|f| f.path == path || within(f))
        {
            return Err(Error::not_found(format!(
                "dataset {id} has no file {path:?}"
            )));
        }
        let full = self.shared.root.join(&info.path).join(path);
        if !full.is_file() {
            if !full.exists() {
                return Err(Error::not_found(format!(
                    "dataset {id} has no file {path:?}"
                )));
            }
            return Err(Error::not_found(format!(
                "dataset {id}'s {path:?} is a folder, not a file"
            )));
        }
        Ok(full)
    }

    /// Dataset `source`'s results, the newest first: those complete.
    pub fn results(&self, source: &str) -> Result<Vec<DatasetInfo>> {
        self.dataset(source)?;
        self.shared.index().results(source, false)
    }

    /// Dataset `source`'s complete results of provenance `key`, each with the recipe's output
    /// it holds, by output.
    pub fn find_results(&self, source: &str, key: &str) -> Result<Vec<(String, DatasetInfo)>> {
        self.dataset(source)?;
        self.shared.index().results_by_key(source, key)
    }

    /// A new artifact of dataset `dataset`, or of a result, made by `maker`; by a run of a
    /// recipe, with its provenance's `key`. The dataset may still be being written.
    pub fn create_artifact(
        &self,
        dataset: &str,
        new: NewArtifact,
        maker: Maker,
        key: Option<String>,
    ) -> Result<ArtifactWriter> {
        let id = uuid::Uuid::now_v7().to_string();
        self.writer_of(id, dataset, new, maker, key)
    }

    /// Keeps `made` with dataset `dataset`, or with a result, as
    /// [`create_artifact`](Self::create_artifact) does.
    pub fn keep_artifact(
        &self,
        dataset: &str,
        made: MadeArtifact,
        key: Option<String>,
    ) -> Result<ArtifactInfo> {
        let mut writer = self.writer_of(made.id, dataset, made.new, made.maker, key)?;
        for (part, pixels) in (0..).zip(made.parts) {
            writer.pixels(part, pixels)?;
        }
        writer.finish()
    }

    fn writer_of(
        &self,
        id: String,
        dataset: &str,
        new: NewArtifact,
        maker: Maker,
        key: Option<String>,
    ) -> Result<ArtifactWriter> {
        let info = self.shared.index().dataset(dataset)?;
        if let Some(frame) = new.frame.filter(|f| info.complete && *f >= info.frames) {
            return Err(Error::invalid_argument(format!(
                "an artifact of frame {frame} of a dataset of {}",
                info.frames
            )));
        }
        let folder = self.shared.root.join(&info.path);
        ArtifactWriter::new(self.shared.clone(), id, &info.id, &folder, new, maker, key)
    }

    /// Dataset `dataset`'s artifacts, the oldest first: those finished.
    pub fn artifacts(&self, dataset: &str) -> Result<Vec<ArtifactInfo>> {
        self.dataset(dataset)?;
        self.shared.index().artifacts(dataset)
    }

    /// Artifact `id`, found by its ID alone, without its dataset (P3.03a): refused unless it is
    /// finished.
    pub fn artifact(&self, id: &str) -> Result<ArtifactInfo> {
        Ok(self.shared.index().artifact(id)?.0)
    }

    /// Pyramid `id`'s levels, to read by regions (P3.03a), or image `id`'s one (P4.08b): refused
    /// for an artifact of another kind, and for one not finished.
    pub fn pyramid(&self, id: &str) -> Result<PyramidReader> {
        let (info, dataset) = self.shared.index().artifact(id)?;
        let dir = self.shared.root.join(dataset).join(ARTIFACTS).join(id);
        PyramidReader::open(&info, &dir)
    }

    /// Volume `id`'s levels, to read by boxes (P3.07a): refused for an artifact of another kind,
    /// and for one not finished.
    pub fn volume(&self, id: &str) -> Result<VolumeReader> {
        let (info, dataset) = self.shared.index().artifact(id)?;
        let dir = self.shared.root.join(dataset).join(ARTIFACTS).join(id);
        VolumeReader::open(&info, &dir)
    }

    /// A new dataset in project `project`, as `spec` says, to be written frame by frame.
    pub fn create_dataset(&self, project: &str, spec: DatasetSpec) -> Result<DatasetWriter> {
        let project = self.shared.index().project(project)?;
        let dir = self.shared.root.join(PROJECTS).join(&project.name);
        self.create(&project, &dir, spec, None)
    }

    /// A new result of dataset `source`, as `spec` says, derived as `derivation` says: in the
    /// source's folder's `results/`, and in its project.
    pub fn create_result(
        &self,
        source: &str,
        spec: DatasetSpec,
        derivation: Derivation,
    ) -> Result<DatasetWriter> {
        let info = self.dataset(source)?;
        if info.source.is_some() {
            return Err(Error::invalid_argument(format!(
                "dataset {source} is a result: a result is derived from a dataset of the instrument's"
            )));
        }
        if derivation.source != info.id {
            return Err(Error::invalid_argument(format!(
                "a result of dataset {source} derived from {}",
                derivation.source
            )));
        }
        let project = self.shared.index().project(&info.project)?;
        let dir = self.shared.root.join(&info.path).join(RESULTS);
        self.create(&project, &dir, spec, Some(derivation))
    }

    /// A new dataset in `project`, in a folder of its own in `parent`.
    fn create(
        &self,
        project: &Project,
        parent: &Path,
        spec: DatasetSpec,
        derived: Option<Derivation>,
    ) -> Result<DatasetWriter> {
        dataset::check_format(spec.format)?;
        if spec.frames == 0
            || spec.width < 2
            || spec.height < 2
            || spec.name.is_empty()
            || !(spec.pixel_size_um.is_finite() && spec.pixel_size_um > 0.0)
            || !(spec.interval_s.is_finite() && spec.interval_s >= 0.0)
            || spec.z_step_um.is_some_and(|z| !(z.is_finite() && z > 0.0))
        {
            return Err(Error::invalid_argument(format!(
                "a dataset of {} frames of {} × {}, named {:?}, its pixels {} µm, {} s apart, its planes {:?} µm",
                spec.frames,
                spec.width,
                spec.height,
                spec.name,
                spec.pixel_size_um,
                spec.interval_s,
                spec.z_step_um
            )));
        }
        let id = uuid::Uuid::now_v7().to_string();
        let dir = parent.join(&id);
        let info = DatasetInfo {
            id: id.clone(),
            project: project.name.clone(),
            name: spec.name.clone(),
            kind: spec.kind.clone(),
            created: UtcTime::now(),
            frames: 0,
            bytes: 0,
            path: dataset::relative(&dir, &self.shared.root),
            complete: false,
            source: derived.as_ref().map(|d| d.source.clone()),
        };
        // Into the index first, marked as being written, so a crash leaves a trace to clear.
        let result = derived.as_ref().map(|d| ResultOf {
            source: &d.source,
            key: &d.key,
            output: &d.output,
        });
        self.shared
            .index()
            .add_dataset(&project.id, &info, result)?;
        let mut writer = DatasetWriter {
            shared: self.shared.clone(),
            info,
            dir: dir.clone(),
            array: None,
            spec,
            frames: Vec::new(),
            names: Vec::new(),
            first: None,
            derived,
            raw: None,
            values: Vec::new(),
            done: false,
        };
        std::fs::create_dir_all(&dir)
            .map_err(|e| Error::internal(format!("{}: {e}", dir.display())))?;
        writer.array = Some(dataset::create_image(&dir, &writer.spec)?);
        Ok(writer)
    }
}

/// A dataset being written. Dropped before [`finish`](Self::finish), it leaves nothing behind.
pub struct DatasetWriter {
    shared: Arc<Shared>,
    info: DatasetInfo,
    dir: PathBuf,
    array: Option<Array<FilesystemStore>>,
    spec: DatasetSpec,
    frames: Vec<tetera_core::frame::meta::FrameMeta>,
    /// Each frame's name, if it was given one.
    names: Vec<Option<String>>,
    first: Option<Samples>,
    derived: Option<Derivation>,
    /// The dataset it was straightened from.
    raw: Option<String>,
    values: Vec<serde_json::Value>,
    done: bool,
}

impl std::fmt::Debug for DatasetWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatasetWriter")
            .field("id", &self.info.id)
            .field("written", &self.frames.len())
            .finish_non_exhaustive()
    }
}

impl DatasetWriter {
    /// Its id.
    pub fn id(&self) -> &str {
        &self.info.id
    }

    /// The bytes a sample of its frames takes: 1 or 2.
    pub fn bytes_per_sample(&self) -> usize {
        self.spec.format.bytes_per_sample()
    }

    /// The frames written so far.
    pub fn written(&self) -> u64 {
        self.frames.len() as u64
    }

    /// Writes `frame`, the next.
    pub fn append(&mut self, frame: &Frame) -> Result<()> {
        self.room()?;
        let samples = dataset::samples(frame, &self.spec)?;
        self.push(samples, frame.meta().clone())
    }

    /// Writes `frame`, the next, with `meta` for its metadata: a scan's, its position as the
    /// stage recorded it (ADR-0022).
    pub fn append_as(
        &mut self,
        frame: &Frame,
        meta: tetera_core::frame::meta::FrameMeta,
    ) -> Result<()> {
        self.room()?;
        let samples = dataset::samples(frame, &self.spec)?;
        self.push(samples, meta)
    }

    /// Writes the next frame from its rows, `packed`, and its metadata, as a frame log keeps
    /// them.
    pub fn append_packed(
        &mut self,
        meta: tetera_core::frame::meta::FrameMeta,
        packed: &[u8],
    ) -> Result<()> {
        self.room()?;
        let samples = dataset::samples_from_packed(packed, &self.spec)?;
        self.push(samples, meta)
    }

    /// Writes the next frame from its `samples`, an RGB frame's interleaved, and its metadata.
    pub fn append_samples(
        &mut self,
        samples: Samples,
        meta: tetera_core::frame::meta::FrameMeta,
    ) -> Result<()> {
        self.append_named(samples, meta, None)
    }

    /// Writes the next frame from its `samples` and its metadata, as
    /// [`append_samples`](Self::append_samples) does, with `name` if it has one: a place's in a
    /// scan, say (P3.04a). The metadata keeps each frame's name.
    pub fn append_named(
        &mut self,
        samples: Samples,
        meta: tetera_core::frame::meta::FrameMeta,
        name: Option<String>,
    ) -> Result<()> {
        self.room()?;
        dataset::check_samples(&samples, &self.spec)?;
        self.push(samples, meta)?;
        *self.names.last_mut().expect("pushed") = name;
        Ok(())
    }

    /// Sets each frame's scalars and tables, for a result's metadata.
    pub fn set_values(&mut self, values: Vec<serde_json::Value>) {
        self.values = values;
    }

    /// Says it is dataset `raw`'s frames straightened (P5.06d).
    pub fn straightened_from(&mut self, raw: &str) {
        self.raw = Some(raw.into());
    }

    fn room(&self) -> Result<()> {
        if self.written() >= self.spec.frames {
            return Err(Error::invalid_argument(format!(
                "dataset {} holds {} frames",
                self.info.id, self.spec.frames
            )));
        }
        Ok(())
    }

    fn push(&mut self, samples: Samples, meta: tetera_core::frame::meta::FrameMeta) -> Result<()> {
        if self.first.is_none() {
            self.first = Some(samples.clone());
        }
        let array = self.array.as_ref().expect("made with the writer");
        dataset::store_frame(array, &self.spec, self.written(), samples)?;
        self.frames.push(meta);
        self.names.push(None);
        Ok(())
    }

    /// Finishes it: the frames written, at least one, its metadata and thumbnail, and its
    /// place in the index, complete.
    pub fn finish(mut self) -> Result<DatasetInfo> {
        let first = self
            .first
            .take()
            .ok_or_else(|| Error::invalid_argument("a dataset of no frames"))?;
        let written = self.written();
        if written != self.spec.frames {
            let array = self.array.as_mut().expect("made with the writer");
            let mut shape = array.shape().to_vec();
            shape[self.spec.frame_axis()] = written;
            array
                .set_shape(shape)
                .map_err(|e| Error::internal(format!("OME-Zarr: {e}")))?;
            array
                .store_metadata()
                .map_err(|e| Error::internal(format!("OME-Zarr: {e}")))?;
            self.spec.frames = written;
        }
        let metadata = Metadata {
            id: self.info.id.clone(),
            created: self.info.created,
            spec: self.spec.clone(),
            frames: std::mem::take(&mut self.frames),
            names: match self.names.iter().any(Option::is_some) {
                true => std::mem::take(&mut self.names),
                false => Vec::new(),
            },
            derived: self.derived.clone(),
            raw: self.raw.clone(),
            values: std::mem::take(&mut self.values),
        };
        let json = serde_json::to_vec_pretty(&metadata)
            .map_err(|e| Error::internal(format!("a dataset's metadata: {e}")))?;
        let write = |name: &str, bytes: &[u8]| {
            let path = self.dir.join(name);
            std::fs::write(&path, bytes)
                .map_err(|e| Error::internal(format!("{}: {e}", path.display())))
        };
        write(METADATA, &json)?;
        write(THUMBNAIL, &dataset::thumbnail(&first, &self.spec)?)?;
        let files = [
            (IMAGE, "ome-zarr", dataset::size(&self.dir.join(IMAGE))),
            (METADATA, "metadata", json.len() as u64),
            (
                THUMBNAIL,
                "thumbnail",
                dataset::size_of(&self.dir.join(THUMBNAIL)),
            ),
        ]
        .map(|(path, kind, bytes)| FileInfo {
            path: path.into(),
            kind: kind.into(),
            bytes,
        });
        self.shared
            .index()
            .complete(&self.info.id, written, &files)?;
        self.done = true;
        let info = self.shared.index().dataset(&self.info.id)?;
        self.shared.tell(&Change::of(What::Made, &info));
        Ok(info)
    }
}

impl Drop for DatasetWriter {
    /// Unfinished: its folder and its place in the index removed.
    fn drop(&mut self) {
        if !self.done {
            self.array = None;
            if let Err(e) = self.shared.remove(&self.info) {
                tracing::warn!("dataset {} not cleared: {e}", self.info.id);
            }
        }
    }
}
