//! `changed_files` and `default_base` against real git repositories: committed, unstaged and
//! untracked changes since the merge base all count (ADR-0005), and pull requests merged since
//! a worktree's local `main` fell behind don't.

use std::fs;
use std::path::Path;
use std::process::Command;
use xtask::gate::{Level, Options};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=xtask",
            "-c",
            "user.email=xtask@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn every_kind_of_change_since_the_merge_base_counts() {
    let dir = std::env::temp_dir().join(format!("xtask-reach-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    fs::write(dir.join("base.txt"), "base\n").unwrap();
    fs::write(dir.join("edited.txt"), "before\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "base"]);
    let base = git(&dir, &["rev-parse", "HEAD"]);

    git(&dir, &["switch", "--quiet", "-c", "phase"]);
    fs::write(dir.join("committed.txt"), "new\n").unwrap();
    git(&dir, &["add", "committed.txt"]);
    git(&dir, &["commit", "--quiet", "-m", "phase"]);
    fs::write(dir.join("edited.txt"), "after\n").unwrap();
    fs::write(dir.join("untracked.txt"), "loose\n").unwrap();

    let (merge_base, files) = xtask::reach::changed_files(&dir, "main").unwrap();
    assert_eq!(merge_base, base);
    assert_eq!(files, ["committed.txt", "edited.txt", "untracked.txt"]);

    // It has no remote: measured from `main`.
    assert_eq!(Options::new(Level::Phase).base_in(&dir), "main");
    let err = xtask::reach::changed_files(&dir, "no-such-branch").unwrap_err();
    assert!(err.contains("no merge base"), "{err}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_worktree_whose_main_fell_behind_measures_its_own_change_alone() {
    let dir = std::env::temp_dir().join(format!("xtask-reach-worktree-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (remote, checkout, worktree) = (dir.join("remote"), dir.join("main"), dir.join("wt"));
    let commit = |at: &Path, file: &str| {
        fs::write(at.join(file), "new\n").unwrap();
        git(at, &["add", "."]);
        git(at, &["commit", "--quiet", "-m", file]);
        git(at, &["rev-parse", "HEAD"])
    };

    // The main checkout, on `main`, and a worktree beside it, on a branch.
    fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--initial-branch=main"]);
    let before = commit(&remote, "base.txt");
    git(&dir, &["clone", "--quiet", "remote", "main"]);
    git(
        &checkout,
        &["worktree", "add", "--quiet", "-b", "fix", "../wt"],
    );

    // A pull request is merged, and the branch is put on top of it. The local `main` stays
    // behind: git won't move it from here.
    let merged = commit(&remote, "merged.txt");
    git(&worktree, &["fetch", "--quiet", "origin"]);
    let refused = Command::new("git")
        .args(["fetch", "--quiet", "origin", "main:main"])
        .current_dir(&worktree)
        .output()
        .unwrap();
    assert!(!refused.status.success(), "git moved a checked-out main");
    git(&worktree, &["rebase", "--quiet", "origin/main"]);
    commit(&worktree, "fix.txt");

    // From the local `main`, the merged change counts as this one's.
    let stale = xtask::reach::changed_files(&worktree, "main").unwrap();
    assert_eq!(stale.0, before);
    assert_eq!(stale.1, ["fix.txt", "merged.txt"]);

    // From the default, it doesn't.
    let mut opts = Options::new(Level::Phase);
    let base = opts.base_in(&worktree);
    assert_eq!(base, "origin/main");
    let (merge_base, files) = xtask::reach::changed_files(&worktree, &base).unwrap();
    assert_eq!(merge_base, merged);
    assert_eq!(files, ["fix.txt"]);

    // A base that's given is kept.
    opts.base = Some("main".into());
    assert_eq!(opts.base_in(&worktree), "main");
    fs::remove_dir_all(&dir).unwrap();
}
