//! Saved report templates (P4.10d″): each a name and its JSON, in `tetera.db`'s
//! `report_templates`, kept until changed or deleted. The store keeps them as text: checking one
//! is the caller's, before it is saved, as the store knows no blocks.

use crate::named::Named;
use std::path::Path;
use tetera_core::Result;

/// The saved report templates: [`Named`]'s, each a template.
#[derive(Debug)]
pub struct Templates(Named);

impl Templates {
    /// The templates in the SQLite file at `database`, their table made if missing.
    pub fn open(database: &Path) -> Result<Self> {
        Named::open(database, "report_templates", "template").map(Self)
    }
}

impl std::ops::Deref for Templates {
    type Target = Named;

    fn deref(&self) -> &Named {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::Recipes;
    use tetera_core::ErrorKind;

    #[test]
    fn templates_are_kept_in_a_table_of_their_own_beside_the_recipes() {
        let dir = std::env::temp_dir().join(format!(
            "tetera-templates-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("tetera.db");
        let recipes = Recipes::open(&db).unwrap();
        let templates = Templates::open(&db).unwrap();
        recipes.save("cells", r#"{"recipe":1}"#).unwrap();
        let saved = templates.save("cells", r#"{"template":1}"#).unwrap();
        assert_eq!(saved.json, r#"{"template":1}"#);
        // Each its own: the same name in both, and one deleted leaves the other.
        assert_eq!(recipes.get("cells").unwrap().json, r#"{"recipe":1}"#);
        templates.delete("cells").unwrap();
        assert_eq!(recipes.list().unwrap().len(), 1);
        // Said as a template's.
        let gone = templates.get("cells").unwrap_err();
        assert_eq!(gone.kind(), ErrorKind::NotFound);
        assert_eq!(gone.to_string(), "no template named \"cells\"");
        let bad = templates.save(" cells", "{}").unwrap_err().to_string();
        assert!(
            bad.starts_with("a template's name, \" cells\": 1 to 64"),
            "{bad}"
        );
        let bad = recipes.save(" cells", "{}").unwrap_err().to_string();
        assert!(bad.starts_with("a recipe's name"), "{bad}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
