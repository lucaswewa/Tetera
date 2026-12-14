//! What the user saves by name, as JSON, in `tetera.db`: recipes (P1.19b) and report templates
//! (P4.10d″), each in a table of its own, kept until changed or deleted. The store keeps them
//! as text: checking one is the caller's, before it is saved, as the store knows neither nodes
//! nor blocks.

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tetera_core::{Error, Result, UtcTime};

/// One saved, as the store has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Saved {
    /// Its name.
    pub name: String,
    /// Its JSON.
    pub json: String,
    /// When it was first saved.
    pub created: UtcTime,
    /// When it was last changed.
    pub changed: UtcTime,
}

/// Things saved by name, in a table of `tetera.db`'s.
#[derive(Debug)]
pub struct Named {
    db: Mutex<Connection>,
    /// The table.
    table: &'static str,
    /// What one is called, in what is said: "recipe", "template".
    noun: &'static str,
}

impl Named {
    /// Those in table `table` of the SQLite file at `database`, made if missing, each called a
    /// `noun`.
    pub(crate) fn open(database: &Path, table: &'static str, noun: &'static str) -> Result<Self> {
        let named = Self {
            db: Mutex::new(Connection::open(database).map_err(|e| sql(noun, e))?),
            table,
            noun,
        };
        let db = named.db();
        db.busy_timeout(Duration::from_secs(5))
            .map_err(|e| named.sql(e))?;
        db.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {table} (
                 name TEXT PRIMARY KEY,
                 json TEXT NOT NULL,
                 created INTEGER NOT NULL,
                 changed INTEGER NOT NULL
             );"
        ))
        .map_err(|e| named.sql(e))?;
        drop(db);
        Ok(named)
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sql(&self, e: rusqlite::Error) -> Error {
        sql(self.noun, e)
    }

    /// Whether `name` names one: 1 to 64 characters, not beginning or ending with a space, and
    /// no control characters.
    fn check_name(&self, name: &str) -> Result<()> {
        let fine = (1..=64).contains(&name.chars().count())
            && !name.starts_with(' ')
            && !name.ends_with(' ')
            && !name.chars().any(char::is_control);
        if fine {
            return Ok(());
        }
        Err(Error::invalid_argument(format!(
            "a {}'s name, {name:?}: 1 to 64 characters, no control characters, beginning and ending with neither a space",
            self.noun
        )))
    }

    /// Saves `json` as `name`: a new one, or changing the one of that name, which keeps when it
    /// was first saved.
    pub fn save(&self, name: &str, json: &str) -> Result<Saved> {
        self.check_name(name)?;
        let now = UtcTime::now().unix_nanos();
        self.db()
            .execute(
                &format!(
                    "INSERT INTO {} (name, json, created, changed) VALUES (?1, ?2, ?3, ?3)
                     ON CONFLICT (name) DO UPDATE SET json = ?2, changed = ?3",
                    self.table
                ),
                params![name, json, now],
            )
            .map_err(|e| self.sql(e))?;
        self.get(name)
    }

    /// The one named `name`.
    pub fn get(&self, name: &str) -> Result<Saved> {
        self.db()
            .query_row(
                &format!(
                    "SELECT name, json, created, changed FROM {} WHERE name = ?1",
                    self.table
                ),
                [name],
                row,
            )
            .optional()
            .map_err(|e| self.sql(e))?
            .ok_or_else(|| self.none(name))
    }

    /// Every one saved, by name.
    pub fn list(&self) -> Result<Vec<Saved>> {
        let db = self.db();
        let mut q = db
            .prepare(&format!(
                "SELECT name, json, created, changed FROM {} ORDER BY name",
                self.table
            ))
            .map_err(|e| self.sql(e))?;
        let rows = q.query_map([], row).map_err(|e| self.sql(e))?;
        rows.map(|r| r.map_err(|e| self.sql(e))).collect()
    }

    /// Deletes the one named `name`.
    pub fn delete(&self, name: &str) -> Result<()> {
        let deleted = self
            .db()
            .execute(
                &format!("DELETE FROM {} WHERE name = ?1", self.table),
                [name],
            )
            .map_err(|e| self.sql(e))?;
        if deleted == 0 {
            return Err(self.none(name));
        }
        Ok(())
    }

    fn none(&self, name: &str) -> Error {
        Error::not_found(format!("no {} named {name:?}", self.noun))
    }
}

fn sql(noun: &str, e: rusqlite::Error) -> Error {
    Error::internal(format!("the {noun}s: {e}"))
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Saved> {
    Ok(Saved {
        name: r.get(0)?,
        json: r.get(1)?,
        created: UtcTime::from_unix_nanos(r.get(2)?),
        changed: UtcTime::from_unix_nanos(r.get(3)?),
    })
}
