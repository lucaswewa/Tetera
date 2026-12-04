//! The kit's command line: what it does, says, and exits with.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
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

#[test]
fn an_install_that_cant_be_fails_and_says_why() {
    let here = std::env::temp_dir();
    let nobody = ["install", "no.tetx", "--server", "http://127.0.0.1:1"];
    for (args, said) in [
        (&nobody[..], "reading no.tetx: "),
        (
            &["install", "no.tetx", "--server", "here"][..],
            "`here` isn't a server",
        ),
    ] {
        let refused = kit(&here, args);
        let why = String::from_utf8(refused.stderr).unwrap();
        assert!(!refused.status.success() && why.starts_with(said), "{why}");
    }
}

/// A server that takes any package as `org.example.a` 1.2.3, has `plan` as its load plan, and
/// refuses each request for a restart: its URL. It ends with the test's process.
fn server(plan: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") && stream.read_line(&mut head).unwrap() > 0 {}
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("Content-Length: "));
            let mut body = vec![0; length.unwrap().parse().unwrap()];
            stream.read_exact(&mut body).unwrap();
            let (status, answer) = match head.split(' ').nth(1).unwrap() {
                "/extensions/packages" => (
                    200,
                    r#"{"id":"org.example.a","version":"1.2.3","changed":true}"#,
                ),
                "/extensions/plan" => (200, plan),
                _ => (503, "{}"),
            };
            let answer = format!("HTTP/1.0 {status} X\r\n\r\n{answer}");
            stream.get_mut().write_all(answer.as_bytes()).unwrap();
        }
    });
    url
}

#[test]
fn an_install_says_what_the_start_did_and_restarts_only_if_asked() {
    let loaded = r#"[{"id":"org.example.a","version":"1.2.3","does":"load"}]"#;
    let failed = r#"[{"id":"org.example.a","version":"1.2.3","does":"failed","why":"no library"}]"#;
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let package = package.to_str().unwrap();
    for (plan, restart, said, why) in [
        (loaded, false, "The server has loaded it\n", ""),
        (loaded, true, "The server has loaded it\n", ""),
        (failed, true, "", "the server hasn't loaded it: no library"),
        ("[]", false, "It is used from the server's next start\n", ""),
        (
            "[]",
            true,
            "Restarting the server...\n",
            "/power/request: status 503",
        ),
    ] {
        let url = server(plan);
        let mut args = vec!["install", package, "--server", &*url];
        if restart {
            args.push("--restart");
        }
        let done = kit(&std::env::temp_dir(), &args);
        let out = String::from_utf8(done.stdout).unwrap();
        let err = String::from_utf8(done.stderr).unwrap();
        assert_eq!(
            out,
            format!("Installed org.example.a 1.2.3\n{said}"),
            "{err}"
        );
        assert_eq!(done.status.success(), why.is_empty(), "{err}");
        assert!(
            err.contains(why) && err.is_empty() == why.is_empty(),
            "{err}"
        );
    }
}
