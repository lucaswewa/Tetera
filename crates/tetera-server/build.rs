//! What the server is built from (P4.11c′): the commit and the commit's date, from git, as
//! `TETERA_COMMIT` and `TETERA_COMMITTED`; and the crates built into it, with their licences,
//! from `cargo metadata`, as `crates.json` in the build's own folder. Each is empty when its
//! tool can't say, as in a copy of the source without its history.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    println!("cargo:rerun-if-changed=build.rs");

    let git = |args: &[&str]| run(Command::new("git").args(args).current_dir(&manifest));
    let commit = git(&["rev-parse", "HEAD"]).unwrap_or_default();
    let committed = git(&["log", "-1", "--format=%cI"]).unwrap_or_default();
    println!("cargo:rustc-env=TETERA_COMMIT={commit}");
    println!("cargo:rustc-env=TETERA_COMMITTED={committed}");
    // Built again when HEAD moves: to another branch, or its branch to another commit.
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
    }
    if let (Some(common), Some(head)) = (
        git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]),
        git(&["symbolic-ref", "-q", "HEAD"]),
    ) {
        println!("cargo:rerun-if-changed={common}/{head}");
        println!("cargo:rerun-if-changed={common}/packed-refs");
    }

    let workspace = manifest.join("../../Cargo.toml");
    println!(
        "cargo:rerun-if-changed={}",
        manifest.join("../../Cargo.lock").display()
    );
    let crates = crates(&workspace).unwrap_or_else(|why| {
        println!("cargo:warning=the crates built into the server aren't recorded: {why}");
        Vec::new()
    });
    let record = serde_json::to_string(&crates).expect("a list of objects is JSON");
    std::fs::write(out.join("crates.json"), record).expect("the build's folder takes a file");
}

/// What `command` prints, trimmed, if it runs and succeeds and prints something.
fn run(command: &mut Command) -> Option<String> {
    let output = command.output().ok().filter(|o| o.status.success())?;
    let said = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!said.is_empty()).then_some(said)
}

/// The crates outside the workspace that the server's normal dependencies reach, on the target
/// built for, each once with its name, version and licence, sorted.
fn crates(workspace: &Path) -> Result<Vec<serde_json::Value>, String> {
    let cargo = std::env::var("CARGO").map_err(|_| "cargo isn't named")?;
    let target = std::env::var("TARGET").map_err(|_| "the target isn't named")?;
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .args(["--filter-platform", &target, "--manifest-path"])
        .arg(workspace)
        .output()
        .map_err(|e| format!("cargo metadata won't run: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("its answer: {e}"))?;
    let members: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("no workspace members")?
        .iter()
        .filter_map(|m| m.as_str())
        .collect();
    let packages = metadata["packages"].as_array().ok_or("no packages")?;
    let id_of = |name: &str| {
        packages
            .iter()
            .find(|p| p["name"] == name && members.contains(&p["id"].as_str().unwrap_or_default()))
            .and_then(|p| p["id"].as_str())
    };
    let me = id_of(env!("CARGO_PKG_NAME")).ok_or("the server isn't in the workspace")?;
    let nodes = metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("no resolve")?;
    let node = |id: &str| nodes.iter().find(|n| n["id"] == id);
    // Every package the server's normal dependencies reach, itself first.
    let mut reached = vec![me.to_string()];
    let mut at = 0;
    while let Some(id) = reached.get(at).cloned() {
        at += 1;
        let Some(node) = node(&id) else { continue };
        for dep in node["deps"].as_array().into_iter().flatten() {
            let normal = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|kind| kind["kind"].is_null());
            let Some(pkg) = dep["pkg"].as_str() else {
                continue;
            };
            if normal && !reached.iter().any(|r| r == pkg) {
                reached.push(pkg.to_string());
            }
        }
    }
    let mut found: Vec<serde_json::Value> = packages
        .iter()
        .filter(|p| {
            let id = p["id"].as_str().unwrap_or_default();
            reached.iter().any(|r| r == id) && !members.contains(&id)
        })
        .map(|p| {
            serde_json::json!({
                "name": p["name"],
                "version": p["version"],
                "licence": p["license"],
            })
        })
        .collect();
    found.sort_by(|a, b| {
        let key = |v: &serde_json::Value| (v["name"].to_string(), v["version"].to_string());
        key(a).cmp(&key(b))
    });
    Ok(found)
}
