//! The index (ADR-0021), in SQLite: projects, their datasets, and each dataset's files. A
//! dataset is listed once it is complete; while it is written, it is marked so, and a dataset
//! still marked when the store opens was abandoned. A result (P1.19a) is a dataset derived
//! from another, its source: listed with it, not in its project, and found by its
//! provenance's key.

use crate::artifact::ArtifactInfo;
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tetera_core::{Error, Result, UtcTime};

fn sql(e: rusqlite::Error) -> Error {
    Error::internal(format!("the datasets' index: {e}"))
}

fn json(artifact: &ArtifactInfo) -> Result<String> {
    serde_json::to_string(artifact).map_err(|e| Error::internal(format!("an artifact: {e}")))
}

/// Adds `files` to dataset `id`'s, or replaces those at their paths. The dataset's bytes are its
/// files' again.
fn put_files(db: &Connection, id: &str, files: &[FileInfo]) -> Result<()> {
    for f in files {
        db.execute(
            "INSERT OR REPLACE INTO files (dataset, path, kind, bytes) VALUES (?1, ?2, ?3, ?4)",
            params![id, f.path, f.kind, f.bytes as i64],
        )
        .map_err(sql)?;
    }
    db.execute(
        "UPDATE datasets SET bytes = (SELECT COALESCE(SUM(bytes), 0) FROM files WHERE dataset = ?1)
         WHERE id = ?1",
        [id],
    )
    .map_err(sql)?;
    Ok(())
}

/// A project: a named folder of datasets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Project {
    /// Its id.
    pub id: String,
    /// Its name, which is also its folder's.
    pub name: String,
    /// When it was made.
    pub created: UtcTime,
    /// How many datasets it has, those complete, their results aside (P4.08a).
    #[serde(default)]
    pub datasets: u64,
}

/// A dataset, as the index has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DatasetInfo {
    /// Its id.
    pub id: String,
    /// Its project's name.
    pub project: String,
    /// Its name.
    pub name: String,
    /// What made it.
    pub kind: String,
    /// When it was made.
    pub created: UtcTime,
    /// Its frames.
    pub frames: u64,
    /// The bytes its files take.
    pub bytes: u64,
    /// Its folder, in the data root.
    pub path: PathBuf,
    /// Whether it is complete: else it is being written.
    pub complete: bool,
    /// For a result, the dataset it was derived from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// One of a dataset's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FileInfo {
    /// Its path, in the dataset's folder.
    pub path: String,
    /// What it is: `ome-zarr`, a folder; `metadata`, `thumbnail` or `export`; or an artifact's,
    /// `artifact`, `table`, `annotations` or `report`.
    pub kind: String,
    /// The bytes it takes, a folder's files in all.
    pub bytes: u64,
}

/// The index.
#[derive(Debug)]
pub struct Index {
    db: Connection,
}

const DATASET: &str =
    "SELECT d.id, p.name, d.name, d.kind, d.created, d.frames, d.bytes, d.path, d.state, r.source,
                              r.output
                       FROM datasets d JOIN projects p ON p.id = d.project
                       LEFT JOIN results r ON r.dataset = d.id";

fn dataset(r: &rusqlite::Row<'_>) -> rusqlite::Result<DatasetInfo> {
    Ok(DatasetInfo {
        id: r.get(0)?,
        project: r.get(1)?,
        name: r.get(2)?,
        kind: r.get(3)?,
        created: UtcTime::from_unix_nanos(r.get(4)?),
        frames: r.get::<_, i64>(5)? as u64,
        bytes: r.get::<_, i64>(6)? as u64,
        path: PathBuf::from(r.get::<_, String>(7)?),
        complete: r.get::<_, String>(8)? == "complete",
        source: r.get(9)?,
    })
}

/// What the index keeps of a result: its source, its provenance's key, and the recipe's
/// output it holds.
#[derive(Debug, Clone, Copy)]
pub struct ResultOf<'a> {
    /// The dataset it was derived from.
    pub source: &'a str,
    /// Its provenance's key.
    pub key: &'a str,
    /// The output it holds.
    pub output: &'a str,
}

impl Index {
    /// The index in the SQLite file at `path`, made if missing.
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path).map_err(sql)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(sql)?;
        db.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS projects (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL UNIQUE,
                 created INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS datasets (
                 id TEXT PRIMARY KEY,
                 project TEXT NOT NULL REFERENCES projects (id),
                 name TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 state TEXT NOT NULL,
                 created INTEGER NOT NULL,
                 frames INTEGER NOT NULL,
                 bytes INTEGER NOT NULL,
                 path TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS files (
                 dataset TEXT NOT NULL REFERENCES datasets (id) ON DELETE CASCADE,
                 path TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 bytes INTEGER NOT NULL,
                 PRIMARY KEY (dataset, path)
             );
             CREATE TABLE IF NOT EXISTS results (
                 dataset TEXT PRIMARY KEY REFERENCES datasets (id) ON DELETE CASCADE,
                 source TEXT NOT NULL REFERENCES datasets (id),
                 key TEXT NOT NULL,
                 output TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS results_by_key ON results (source, key);
             CREATE TABLE IF NOT EXISTS artifacts (
                 id TEXT PRIMARY KEY,
                 dataset TEXT NOT NULL REFERENCES datasets (id) ON DELETE CASCADE,
                 kind TEXT NOT NULL,
                 key TEXT,
                 state TEXT NOT NULL,
                 info TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS artifacts_of ON artifacts (dataset);
             CREATE TABLE IF NOT EXISTS renamings (
                 project TEXT PRIMARY KEY REFERENCES projects (id) ON DELETE CASCADE,
                 name TEXT NOT NULL
             );",
        )
        .map_err(sql)?;
        Ok(Self { db })
    }

    /// Adds `project`: refused if one of its name exists.
    pub fn add_project(&self, project: &Project) -> Result<()> {
        self.db
            .execute(
                "INSERT INTO projects (id, name, created) VALUES (?1, ?2, ?3)",
                params![project.id, project.name, project.created.unix_nanos()],
            )
            .map_err(|e| match e.sqlite_error_code() {
                Some(rusqlite::ErrorCode::ConstraintViolation) => {
                    Error::invalid_argument(format!("a project named {:?} exists", project.name))
                }
                _ => sql(e),
            })?;
        Ok(())
    }

    /// Every project, by name.
    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut q = self
            .db
            .prepare(
                "SELECT p.id, p.name, p.created,
                     (SELECT COUNT(*) FROM datasets d LEFT JOIN results r ON r.dataset = d.id
                      WHERE d.project = p.id AND d.state = 'complete' AND r.source IS NULL)
                 FROM projects p ORDER BY p.name",
            )
            .map_err(sql)?;
        let rows = q
            .query_map([], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created: UtcTime::from_unix_nanos(r.get(2)?),
                    datasets: r.get::<_, i64>(3)? as u64,
                })
            })
            .map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Project `id` (P4.08a).
    pub fn project_of(&self, id: &str) -> Result<Project> {
        self.projects()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::not_found(format!("no project {id}")))
    }

    /// Refuses, as busy, while a dataset or an artifact in `project` is being written (P4.08a).
    pub fn settled(&self, project: &Project) -> Result<()> {
        let writing: i64 = self
            .db
            .query_row(
                "SELECT (SELECT COUNT(*) FROM datasets WHERE project = ?1 AND state = 'writing')
                      + (SELECT COUNT(*) FROM artifacts a JOIN datasets d ON d.id = a.dataset
                         WHERE d.project = ?1 AND a.state = 'writing')",
                [&project.id],
                |r| r.get(0),
            )
            .map_err(sql)?;
        if writing > 0 {
            return Err(Error::busy(format!(
                "project {:?} is being written to",
                project.name
            )));
        }
        Ok(())
    }

    /// Notes that project `id` is about to be renamed `name` (P4.08a), until
    /// [`rename_project`](Self::rename_project) or [`forget`](Self::forget).
    pub fn intend(&self, id: &str, name: &str) -> Result<()> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO renamings (project, name) VALUES (?1, ?2)",
                [id, name],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// Forgets that project `id` was about to be renamed.
    pub fn forget(&self, id: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM renamings WHERE project = ?1", [id])
            .map_err(sql)?;
        Ok(())
    }

    /// The projects about to be renamed: left so by a crash. Each with its new name.
    pub fn intended(&self) -> Result<Vec<(Project, String)>> {
        let mut q = self
            .db
            .prepare("SELECT project, name FROM renamings")
            .map_err(sql)?;
        let rows = q
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))
            .map_err(sql)?;
        rows.map(|r| {
            let (id, name) = r.map_err(sql)?;
            Ok((self.project_of(&id)?, name))
        })
        .collect()
    }

    /// Gives `project` the name `name`, and its datasets' paths in the folder `from` the folder
    /// `to` for it, both in the data root; and forgets that it was about to be (P4.08a).
    pub fn rename_project(
        &mut self,
        project: &Project,
        name: &str,
        [from, to]: [&str; 2],
    ) -> Result<()> {
        let t = self.db.transaction().map_err(sql)?;
        t.execute(
            "UPDATE projects SET name = ?2 WHERE id = ?1",
            [&project.id, name],
        )
        .map_err(sql)?;
        t.execute(
            "UPDATE datasets SET path = ?3 || substr(path, length(?2) + 1)
             WHERE project = ?1 AND substr(path, 1, length(?2) + 1) = ?2 || '/'",
            [&project.id, from, to],
        )
        .map_err(sql)?;
        t.execute("DELETE FROM renamings WHERE project = ?1", [&project.id])
            .map_err(sql)?;
        t.commit().map_err(sql)
    }

    /// Removes `project`, which is empty (P4.08a): busy if a dataset was made in it meanwhile.
    pub fn remove_project(&self, project: &Project) -> Result<()> {
        self.db
            .execute("DELETE FROM projects WHERE id = ?1", [&project.id])
            .map_err(|e| match e.sqlite_error_code() {
                Some(rusqlite::ErrorCode::ConstraintViolation) => Error::busy(format!(
                    "a dataset was made in project {:?} meanwhile",
                    project.name
                )),
                _ => sql(e),
            })?;
        Ok(())
    }

    /// Gives dataset `id` the name `name`, its `files` being those changed for it (P4.08a).
    pub fn rename_dataset(&mut self, id: &str, name: &str, files: &[FileInfo]) -> Result<()> {
        let t = self.db.transaction().map_err(sql)?;
        t.execute("UPDATE datasets SET name = ?2 WHERE id = ?1", [id, name])
            .map_err(sql)?;
        put_files(&t, id, files)?;
        t.commit().map_err(sql)
    }

    /// The project named `name`.
    pub fn project(&self, name: &str) -> Result<Project> {
        self.projects()?
            .into_iter()
            .find(|p| p.name == name)
            .ok_or_else(|| Error::not_found(format!("no project named {name:?}")))
    }

    /// Adds `dataset`, being written, to project `project_id`; a result, with what it is the
    /// result of.
    pub fn add_dataset(
        &mut self,
        project_id: &str,
        dataset: &DatasetInfo,
        result: Option<ResultOf<'_>>,
    ) -> Result<()> {
        let t = self.db.transaction().map_err(sql)?;
        t.execute(
            "INSERT INTO datasets (id, project, name, kind, state, created, frames, bytes, path)
             VALUES (?1, ?2, ?3, ?4, 'writing', ?5, 0, 0, ?6)",
            params![
                dataset.id,
                project_id,
                dataset.name,
                dataset.kind,
                dataset.created.unix_nanos(),
                dataset.path.to_string_lossy()
            ],
        )
        .map_err(sql)?;
        if let Some(r) = result {
            t.execute(
                "INSERT INTO results (dataset, source, key, output) VALUES (?1, ?2, ?3, ?4)",
                params![dataset.id, r.source, r.key, r.output],
            )
            .map_err(sql)?;
        }
        t.commit().map_err(sql)
    }

    /// Marks dataset `id` complete, with its frames and files.
    pub fn complete(&mut self, id: &str, frames: u64, files: &[FileInfo]) -> Result<()> {
        let t = self.db.transaction().map_err(sql)?;
        let changed = t
            .execute(
                "UPDATE datasets SET state = 'complete', frames = ?2 WHERE id = ?1",
                params![id, frames as i64],
            )
            .map_err(sql)?;
        if changed != 1 {
            return Err(Error::not_found(format!("no dataset {id} being written")));
        }
        // Its artifacts' files may be there already.
        put_files(&t, id, files)?;
        t.commit().map_err(sql)
    }

    /// Adds `file` to dataset `id`'s files, or replaces the one at its path: an export's
    /// (P1.19c). The dataset's bytes are its files' again.
    pub fn add_file(&mut self, id: &str, file: &FileInfo) -> Result<()> {
        let t = self.db.transaction().map_err(sql)?;
        put_files(&t, id, std::slice::from_ref(file))?;
        t.commit().map_err(sql)
    }

    /// Adds `artifact`, being written.
    pub fn add_artifact(&self, artifact: &ArtifactInfo) -> Result<()> {
        self.db
            .execute(
                "INSERT INTO artifacts (id, dataset, kind, key, state, info)
                 VALUES (?1, ?2, ?3, ?4, 'writing', ?5)",
                params![
                    artifact.id,
                    artifact.dataset,
                    serde_json::json!(artifact.kind).as_str(),
                    artifact.key,
                    json(artifact)?
                ],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// Marks `artifact` finished, its files among its dataset's.
    pub fn complete_artifact(&mut self, artifact: &ArtifactInfo) -> Result<()> {
        let t = self.db.transaction().map_err(sql)?;
        let changed = t
            .execute(
                "UPDATE artifacts SET state = 'complete', info = ?2 WHERE id = ?1",
                params![artifact.id, json(artifact)?],
            )
            .map_err(sql)?;
        if changed != 1 {
            return Err(Error::not_found(format!(
                "no artifact {} being written",
                artifact.id
            )));
        }
        put_files(&t, &artifact.dataset, &artifact.files)?;
        t.commit().map_err(sql)
    }

    /// Removes artifact `id`, unfinished, from the index.
    pub fn remove_artifact(&self, id: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM artifacts WHERE id = ?1", [id])
            .map_err(sql)?;
        Ok(())
    }

    /// Dataset `dataset`'s finished artifacts, the oldest first, by id as in
    /// [`Index::datasets`].
    pub fn artifacts(&self, dataset: &str) -> Result<Vec<ArtifactInfo>> {
        let mut q = self
            .db
            .prepare(
                "SELECT info FROM artifacts WHERE dataset = ?1 AND state = 'complete' ORDER BY id",
            )
            .map_err(sql)?;
        let rows = q
            .query_map([dataset], |r| r.get::<_, String>(0))
            .map_err(sql)?;
        rows.map(|r| {
            serde_json::from_str(&r.map_err(sql)?)
                .map_err(|e| Error::internal(format!("an artifact in the index: {e}")))
        })
        .collect()
    }

    /// Artifact `id`, finished, and its dataset's folder in the data root (P3.03a).
    pub fn artifact(&self, id: &str) -> Result<(ArtifactInfo, PathBuf)> {
        let found = self
            .db
            .query_row(
                "SELECT a.info, d.path FROM artifacts a JOIN datasets d ON d.id = a.dataset
                 WHERE a.id = ?1 AND a.state = 'complete'",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(sql)?
            .ok_or_else(|| Error::not_found(format!("no artifact {id}")))?;
        let info = serde_json::from_str(&found.0)
            .map_err(|e| Error::internal(format!("an artifact in the index: {e}")))?;
        Ok((info, found.1.into()))
    }

    /// The artifacts still being written: each one's id, and its dataset's folder in the data
    /// root.
    pub fn writing_artifacts(&self) -> Result<Vec<(String, PathBuf)>> {
        let mut q = self
            .db
            .prepare(
                "SELECT a.id, d.path FROM artifacts a JOIN datasets d ON d.id = a.dataset
                 WHERE a.state = 'writing'",
            )
            .map_err(sql)?;
        let rows = q
            .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?.into())))
            .map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Removes dataset `id` and its files from the index.
    pub fn remove_dataset(&self, id: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM datasets WHERE id = ?1", [id])
            .map_err(sql)?;
        Ok(())
    }

    /// Project `project`'s complete datasets, the newest first: results aside, which are
    /// listed with their source. The newest by id, a UUID v7, which one process makes in
    /// order whatever the wall clock does. Not by `created`, which WSL's clock steps (R11)
    /// can put before an older dataset's.
    pub fn datasets(&self, project: &str) -> Result<Vec<DatasetInfo>> {
        let mut q = self
            .db
            .prepare(&format!(
                "{DATASET} WHERE p.name = ?1 AND d.state = 'complete' AND r.source IS NULL
                 ORDER BY d.id DESC"
            ))
            .map_err(sql)?;
        let rows = q.query_map([project], dataset).map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Dataset `source`'s results, the newest first, by id as in [`Index::datasets`]:
    /// complete ones, or every one, as it is written too, with `all`.
    pub fn results(&self, source: &str, all: bool) -> Result<Vec<DatasetInfo>> {
        let complete = if all { "" } else { "AND d.state = 'complete'" };
        let mut q = self
            .db
            .prepare(&format!(
                "{DATASET} WHERE r.source = ?1 {complete} ORDER BY d.id DESC"
            ))
            .map_err(sql)?;
        let rows = q.query_map([source], dataset).map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Dataset `source`'s complete results of provenance `key`: each with the output it holds,
    /// by output.
    pub fn results_by_key(&self, source: &str, key: &str) -> Result<Vec<(String, DatasetInfo)>> {
        let mut q = self
            .db
            .prepare(&format!(
                "{DATASET} WHERE r.source = ?1 AND r.key = ?2 AND d.state = 'complete'
                 ORDER BY r.output"
            ))
            .map_err(sql)?;
        let rows = q
            .query_map(params![source, key], |r| Ok((r.get(10)?, dataset(r)?)))
            .map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Dataset `id`, complete or not.
    pub fn dataset(&self, id: &str) -> Result<DatasetInfo> {
        self.db
            .query_row(&format!("{DATASET} WHERE d.id = ?1"), [id], dataset)
            .optional()
            .map_err(sql)?
            .ok_or_else(|| Error::not_found(format!("no dataset {id}")))
    }

    /// The datasets still being written.
    pub fn writing(&self) -> Result<Vec<DatasetInfo>> {
        let mut q = self
            .db
            .prepare(&format!("{DATASET} WHERE d.state = 'writing'"))
            .map_err(sql)?;
        let rows = q.query_map([], dataset).map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Dataset `id`'s files.
    pub fn files(&self, id: &str) -> Result<Vec<FileInfo>> {
        let mut q = self
            .db
            .prepare("SELECT path, kind, bytes FROM files WHERE dataset = ?1 ORDER BY path")
            .map_err(sql)?;
        let rows = q
            .query_map([id], |r| {
                Ok(FileInfo {
                    path: r.get(0)?,
                    kind: r.get(1)?,
                    bytes: r.get::<_, i64>(2)? as u64,
                })
            })
            .map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }
}
