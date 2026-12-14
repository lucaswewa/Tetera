//! Saved recipes (P1.19b): each a name and its JSON, in `tetera.db`'s `recipes`, kept until
//! changed or deleted. The store keeps them as text: checking one against the registry is the
//! caller's, before it is saved, as the store knows no nodes.

use crate::named::Named;
use std::path::Path;
use tetera_core::Result;

/// The saved recipes: [`Named`]'s, each a recipe.
#[derive(Debug)]
pub struct Recipes(Named);

impl Recipes {
    /// The recipes in the SQLite file at `database`, their table made if missing.
    pub fn open(database: &Path) -> Result<Self> {
        Named::open(database, "recipes", "recipe").map(Self)
    }
}

impl std::ops::Deref for Recipes {
    type Target = Named;

    fn deref(&self) -> &Named {
        &self.0
    }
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
