//! The app's side of the gates (P4.01a, ADR-0035): where it is, and whether its `node_modules`
//! must be made again from the lock before its checks run.

use std::path::Path;

/// The app's folder, from the workspace's root.
pub const DIR: &str = "web";

/// What the gate leaves in `node_modules` after `npm ci`: a copy of the lock it was made from.
pub const RECORD: &str = "node_modules/.tetera-lock.json";

/// The lock.
pub const LOCK: &str = "package-lock.json";

/// Whether the repository at `root` holds the app: its `package.json`. A workspace without it,
/// such as the gate's own tests' scratch workspaces, has no app to check.
pub fn present(root: &Path) -> bool {
    root.join(DIR).join("package.json").is_file()
}

/// npm, or the program `TETERA_NPM` names.
pub fn npm() -> String {
    std::env::var("TETERA_NPM").unwrap_or_else(|_| "npm".to_string())
}

/// Why `npm ci` must run, given the lock, the gate's record of the lock `node_modules` was made
/// from, and whether `node_modules` is there; `None` when it matches the lock.
pub fn ci_reason(lock: &[u8], record: Option<&[u8]>, has_modules: bool) -> Option<&'static str> {
    if !has_modules {
        Some("`node_modules` is missing")
    } else if record.is_none() {
        Some("`node_modules` has no record of the lock it was made from")
    } else if record != Some(lock) {
        Some("the lock changed since `node_modules` was made")
    } else {
        None
    }
}

/// Why `npm ci` must run in the app's folder `web`, or `None`.
pub fn ci_needed(web: &Path) -> Result<Option<&'static str>, String> {
    let lock = std::fs::read(web.join(LOCK))
        .map_err(|e| format!("can't read {}: {e}", web.join(LOCK).display()))?;
    let record = std::fs::read(web.join(RECORD)).ok();
    Ok(ci_reason(
        &lock,
        record.as_deref(),
        web.join("node_modules").is_dir(),
    ))
}

/// Records that `node_modules` in `web` was made from its lock, after `npm ci`.
pub fn record_lock(web: &Path) -> Result<(), String> {
    std::fs::copy(web.join(LOCK), web.join(RECORD))
        .map(drop)
        .map_err(|e| {
            format!(
                "can't record the lock in {}: {e}",
                web.join(RECORD).display()
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npm_ci_runs_when_node_modules_is_missing_unrecorded_or_older_than_the_lock() {
        let lock = b"{\"lockfileVersion\": 3}";
        assert_eq!(
            ci_reason(lock, None, false),
            Some("`node_modules` is missing")
        );
        assert_eq!(
            ci_reason(lock, Some(lock), false),
            Some("`node_modules` is missing")
        );
        assert_eq!(
            ci_reason(lock, None, true),
            Some("`node_modules` has no record of the lock it was made from")
        );
        assert_eq!(
            ci_reason(lock, Some(b"{}"), true),
            Some("the lock changed since `node_modules` was made")
        );
        assert_eq!(ci_reason(lock, Some(lock), true), None);
    }

    #[test]
    fn the_app_is_present_when_its_package_is() {
        let root = std::env::temp_dir().join(format!("xtask-web-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(DIR)).unwrap();
        assert!(!present(&root), "a folder alone");
        std::fs::write(root.join(DIR).join("package.json"), "{}").unwrap();
        assert!(present(&root));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_record_is_read_and_written_beside_the_modules() {
        let dir = std::env::temp_dir().join(format!("xtask-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("node_modules")).unwrap();
        assert!(ci_needed(&dir).unwrap_err().contains("package-lock.json"));
        std::fs::write(dir.join(LOCK), "{\"a\": 1}").unwrap();
        assert!(ci_needed(&dir).unwrap().is_some());
        record_lock(&dir).unwrap();
        assert_eq!(ci_needed(&dir).unwrap(), None);
        std::fs::write(dir.join(LOCK), "{\"a\": 2}").unwrap();
        assert_eq!(
            ci_needed(&dir).unwrap(),
            Some("the lock changed since `node_modules` was made")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
