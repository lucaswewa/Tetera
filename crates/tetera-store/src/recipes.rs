//! Saved recipes (P1.19b): each a name and its JSON, in `tetera.db`'s `recipes`, kept until
//! changed or deleted. The store keeps them as text: checking one against the registry is the
//! caller's, before it is saved, as the store knows no nodes.

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tetera_core::{Error, Result, UtcTime};

fn sql(e: rusqlite::Error) -> Error {
    Error::internal(format!("the recipes: {e}"))
}

/// A saved recipe, as the store has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SavedRecipe {
    /// Its name, the recipe's own.
    pub name: String,
    /// Its JSON.
    pub json: String,
    /// When it was first saved.
    pub created: UtcTime,
    /// When it was last changed.
    pub changed: UtcTime,
}

/// The saved recipes.
#[derive(Debug)]
pub struct Recipes {
    db: Mutex<Connection>,
}

/// Whether `name` names a recipe: 1 to 64 characters, not beginning or ending with a space,
/// and no control characters.
fn check_name(name: &str) -> Result<()> {
    let fine = (1..=64).contains(&name.chars().count())
        && !name.starts_with(' ')
        && !name.ends_with(' ')
        && !name.chars().any(char::is_control);
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_argument(format!(
            "a recipe's name, {name:?}: 1 to 64 characters, no control characters, beginning and ending with neither a space"
        )))
    }
}

impl Recipes {
    /// The recipes in the SQLite file at `database`, its table made if missing.
    pub fn open(database: &Path) -> Result<Self> {
        let db = Connection::open(database).map_err(sql)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(sql)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS recipes (
                 name TEXT PRIMARY KEY,
                 json TEXT NOT NULL,
                 created INTEGER NOT NULL,
                 changed INTEGER NOT NULL
             );",
        )
        .map_err(sql)?;
        Ok(Self { db: Mutex::new(db) })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Saves `json` as recipe `name`: a new one, or changing the one of that name, which keeps
    /// when it was first saved.
    pub fn save(&self, name: &str, json: &str) -> Result<SavedRecipe> {
        check_name(name)?;
        let now = UtcTime::now().unix_nanos();
        self.db()
            .execute(
                "INSERT INTO recipes (name, json, created, changed) VALUES (?1, ?2, ?3, ?3)
                 ON CONFLICT (name) DO UPDATE SET json = ?2, changed = ?3",
                params![name, json, now],
            )
            .map_err(sql)?;
        self.get(name)
    }

    /// Recipe `name`.
    pub fn get(&self, name: &str) -> Result<SavedRecipe> {
        self.db()
            .query_row(
                "SELECT name, json, created, changed FROM recipes WHERE name = ?1",
                [name],
                row,
            )
            .optional()
            .map_err(sql)?
            .ok_or_else(|| Error::not_found(format!("no recipe named {name:?}")))
    }

    /// Every saved recipe, by name.
    pub fn list(&self) -> Result<Vec<SavedRecipe>> {
        let db = self.db();
        let mut q = db
            .prepare("SELECT name, json, created, changed FROM recipes ORDER BY name")
            .map_err(sql)?;
        let rows = q.query_map([], row).map_err(sql)?;
        rows.map(|r| r.map_err(sql)).collect()
    }

    /// Deletes recipe `name`.
    pub fn delete(&self, name: &str) -> Result<()> {
        let deleted = self
            .db()
            .execute("DELETE FROM recipes WHERE name = ?1", [name])
            .map_err(sql)?;
        if deleted == 0 {
            return Err(Error::not_found(format!("no recipe named {name:?}")));
        }
        Ok(())
    }
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SavedRecipe> {
    Ok(SavedRecipe {
        name: r.get(0)?,
        json: r.get(1)?,
        created: UtcTime::from_unix_nanos(r.get(2)?),
        changed: UtcTime::from_unix_nanos(r.get(3)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A `tetera.db` of the test's own, its folder removed when it drops.
    struct Db(std::path::PathBuf);

    impl Db {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("tetera-recipes-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> std::path::PathBuf {
            self.0.join("tetera.db")
        }
    }

    impl Drop for Db {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_recipe_is_saved_changed_listed_and_deleted() {
        let db = Db::new();
        let recipes = Recipes::open(&db.path()).unwrap();
        assert!(recipes.list().unwrap().is_empty());
        let first = recipes
            .save("smooth", r#"{"name":"smooth","v":1}"#)
            .unwrap();
        assert_eq!(
            (first.name.as_str(), first.json.as_str()),
            ("smooth", r#"{"name":"smooth","v":1}"#)
        );
        assert_eq!(first.created, first.changed);
        recipes.save("a stain", "{}").unwrap();
        // Changed: its JSON and when, not when it was first saved.
        let changed = recipes
            .save("smooth", r#"{"name":"smooth","v":2}"#)
            .unwrap();
        assert_eq!(changed.created, first.created);
        assert!(changed.changed >= first.changed);
        assert_eq!(recipes.get("smooth").unwrap(), changed);
        let names: Vec<String> = recipes
            .list()
            .unwrap()
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, ["a stain", "smooth"], "by name");
        // Kept across opening again, beside the index's tables in the same file.
        drop(recipes);
        let _index = crate::Index::open(&db.path()).unwrap();
        let recipes = Recipes::open(&db.path()).unwrap();
        assert_eq!(recipes.get("smooth").unwrap(), changed);
        recipes.delete("smooth").unwrap();
        assert_eq!(
            recipes.get("smooth").unwrap_err().kind(),
            tetera_core::ErrorKind::NotFound
        );
        assert_eq!(
            recipes.delete("smooth").unwrap_err().kind(),
            tetera_core::ErrorKind::NotFound
        );
        assert_eq!(recipes.list().unwrap().len(), 1);
    }

    #[test]
    fn names_that_name_no_recipe_are_refused() {
        let db = Db::new();
        let recipes = Recipes::open(&db.path()).unwrap();
        let long = "x".repeat(65);
        for bad in ["", " lead", "trail ", "a\nb", "tab\there", long.as_str()] {
            let e = recipes.save(bad, "{}").unwrap_err();
            assert_eq!(e.kind(), tetera_core::ErrorKind::InvalidArgument, "{bad:?}");
        }
        assert!(recipes.list().unwrap().is_empty());
        // 64 characters, spaces and other scripts within, are a name.
        let ok = format!("é {}", "y".repeat(62));
        recipes.save(&ok, "{}").unwrap();
        recipes.save("denoise, then colour (v2)", "{}").unwrap();
        assert_eq!(recipes.list().unwrap().len(), 2);
    }
}
