//! The kit's command line: what it does, says, and exits with.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder of the test's own, removed when it drops.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The kit, run in `folder` with `args`, its uv one that says that every lock file is right.
fn kit(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tetera-kit"))
        .args(args)
        .env("TETERA_UV", "/bin/true")
        .current_dir(folder)
        .output()
        .unwrap()
}

#[test]
fn it_makes_and_packs_and_says_so() {
    let name = format!("tetera-kit-cli-{}", std::process::id());
    let scratch = Scratch(std::env::temp_dir().join(name));
    std::fs::create_dir_all(&scratch.0).unwrap();
    for (language, id, test) in [
        ("rust", "org.example.one", "cargo test"),
        ("python", "org.example.two", "uv run pytest"),
    ] {
        let made = kit(&scratch.0, &["new", language, id]);
        let said = String::from_utf8(made.stdout).unwrap();
        assert!(made.status.success(), "{said}");
        assert!(said.contains(&format!("Made {id} in ./ext-")), "{said}");
        assert!(said.contains(&format!("Test it there:   {test}")), "{said}");
    }
    assert!(scratch.0.join("ext-one/src/lib.rs").is_file());

    // Two at once, into a folder; then one that can't be.
    let two = ["pack", "ext-two", "ext-two", "--into", "packages"];
    let packed = kit(&scratch.0, &two);
    let said = String::from_utf8(packed.stdout).unwrap();
    assert!(packed.status.success(), "{said}");
    assert_eq!(
        said.matches("Packed org.example.two 0.1.0:").count(),
        2,
        "{said}"
    );
    assert!(said.contains("  ext_two.py: "), "{said}");
    assert!(
        said.contains("packages/org.example.two-0.1.0.tetx: "),
        "{said}"
    );
    assert!(
        scratch
            .0
            .join("packages/org.example.two-0.1.0.tetx")
            .is_file()
    );
    let refused = kit(&scratch.0, &["pack", "nothing"]);
    let said = String::from_utf8(refused.stderr).unwrap();
    assert!(!refused.status.success());
    assert!(
        said.starts_with("nothing: reading nothing/manifest.toml: "),
        "{said}"
    );
}
