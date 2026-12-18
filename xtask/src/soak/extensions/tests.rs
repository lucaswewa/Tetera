use super::super::tests::{Behaves, Fake, LIMITS, Worker, scratch, sleeper};
use super::*;

#[test]
fn the_worker_is_killed_now_and_then_but_not_thrice_in_a_minute() {
    for (minutes, every) in [(1, 40), (2, 40), (5, 75), (60, 120)] {
        let every = Duration::from_secs(every);
        assert_eq!(kill_every(Duration::from_secs(60 * minutes)), every);
    }
}

#[test]
fn the_samples_are_packed_or_the_node_that_leaks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for leak in [false, true] {
        for folder in folders(leak) {
            let manifest = root.join(folder).join("manifest.toml");
            assert!(manifest.is_file(), "{}", manifest.display());
        }
        assert_eq!(folders(leak)[0].ends_with("leak"), leak);
    }
}

#[test]
fn packages_are_installed_and_must_be_loaded() {
    let fake = Fake::start(Behaves::default());
    let dir = scratch("packages");
    let (taken, refused) = (dir.join("a.tetx"), dir.join("b.tetx"));
    std::fs::write(&taken, "abc").unwrap();
    std::fs::write(&refused, "abcd").unwrap();
    let ids = install(fake.addr, std::slice::from_ref(&taken)).unwrap();
    assert_eq!(ids, ["org.example.a"]);
    let why = install(fake.addr, &[taken, refused]).unwrap_err();
    assert!(
        why.contains("b.tetx: it wasn't installed") && why.contains("the package is refused"),
        "{why}"
    );
    let why = install(fake.addr, &[dir.join("none")]).unwrap_err();
    assert!(why.contains("none: No such file"), "{why}");

    loaded(fake.addr, &ids).unwrap();
    for (id, says) in [
        ("org.example.b", "wasn't loaded: \"its library is gone\""),
        ("org.example.c", "isn't in the server's plan"),
    ] {
        let why = loaded(fake.addr, &[ids[0].clone(), id.to_owned()]).unwrap_err();
        assert!(why.contains(id) && why.contains(says), "{why}");
    }
}

#[test]
fn the_live_recipe_has_a_rust_node_and_a_python_one() {
    for (leak, rust) in [(false, "samples.invert"), (true, "fixture.leak")] {
        let fake = Fake::start(Behaves::default());
        save_recipe(fake.addr, leak, LIMITS).unwrap();
        let saved = &fake.posted("/pipeline/save_recipe")[0];
        // Each takes the one before's picture, and the view is the last's.
        for said in [rust, "samples.threshold", "soak view", "rust.image"] {
            assert!(saved.contains(&format!("\"{said}\"")), "{said}: {saved}");
        }
        let view = "\"outputs\":{\"image\":\"python.image\"}";
        assert!(saved.contains(view), "{saved}");
    }
}

#[test]
fn extensions_that_wont_pack_are_said() {
    // No extension kit is there to pack them.
    let dir = scratch("pack");
    let why = pack(&dir, &dir, false).unwrap_err();
    assert!(why.contains("the extensions won't pack"), "{why}");
    assert!(dir.join("pack.log").is_file());
}

#[test]
fn the_packages_are_the_tetx_files_by_name() {
    let dir = scratch("listed");
    for name in ["b.tetx", "a.tetx", "c.txt", "tetx"] {
        std::fs::write(dir.join(name), b"").unwrap();
    }
    std::fs::create_dir(dir.join("d")).unwrap();
    let found = packages_in(&dir).unwrap();
    assert_eq!(found, [dir.join("a.tetx"), dir.join("b.tetx")]);
    let why = packages_in(&dir.join("none")).unwrap_err();
    assert!(why.contains("none"), "{why}");
}

#[test]
fn the_kills_stop_when_halted_even_with_no_time_to_wait() {
    let load = Load::default();
    let halt = AtomicBool::new(true);
    let began = Instant::now();
    kills(&load, &halt, Duration::ZERO, Duration::ZERO, &Vec::new);
    assert!(began.elapsed() < BACK, "{:?}", began.elapsed());
    assert_eq!(load.kills.load(Ordering::Relaxed), 0);
}

#[test]
fn a_servers_workers_are_its_own_and_their_memory_is_read() {
    // Two processes of this one, which is the server: one is called as a worker is. Each waits on
    // its input without a process of its own: a loop of `sleep` forks, and the fork is called as
    // its parent until it runs `sleep`, a worker's own worker for that moment.
    let process = |name: &str| {
        let mut shell = Command::new("sh");
        shell.args(["-c", "read -r line", name]);
        shell.stdin(std::process::Stdio::piped());
        shell.spawn().unwrap()
    };
    let (mut worker, mut other) = (process("tetera_ext.worker"), process("tetera_ext"));
    let began = Instant::now();
    // A process has its own name once it has begun.
    while workers(std::process::id()).is_empty() && began.elapsed() < BACK {
        std::thread::sleep(LOOK);
    }
    let found = workers(std::process::id());
    let of_another = workers(worker.id());
    let used = memory(&found);
    let twice = memory(&[worker.id(), worker.id()]);
    for child in [&mut worker, &mut other] {
        child.kill().unwrap();
        child.wait().unwrap();
    }
    assert_eq!(found, [worker.id()]);
    assert!(of_another.is_empty(), "{of_another:?}");
    assert!(used.is_some_and(|mib| mib > 0.1 && mib < 100.0), "{used:?}");
    let (one, two) = (used.unwrap_or_default(), twice.unwrap_or_default());
    assert!(
        two > one * 1.5 && two < one * 2.5,
        "{two} MiB for two, {one} for one"
    );
    assert_eq!(memory(&[]), None);
    assert_eq!(memory(&found), None, "it has ended");
}

#[test]
fn a_servers_shared_memory_is_its_own() {
    let dir = scratch("shared");
    for (name, mib) in [("tetera-7-0", 1), ("tetera-7-12", 2), ("tetera-77-0", 4)] {
        std::fs::write(dir.join(name), vec![0; mib << 20]).unwrap();
    }
    assert_eq!(shared(&dir, 7), 3.0);
    assert_eq!(shared(&dir, 8), 0.0);
    assert_eq!(shared(&dir.join("none"), 7), 0.0);
}

/// Only whether it may be killed: nothing is killed here.
#[test]
fn only_one_process_may_be_killed_at_a_time() {
    for (pid, one) in [
        (0, false),
        (1, false),
        (2, true),
        (i32::MAX as u32, true),
        (i32::MAX as u32 + 1, false),
        (u32::MAX, false),
    ] {
        assert_eq!(is_one(pid), one, "{pid}");
    }
}

/// Kills the workers that `find` finds, each 50 ms, until `enough`: what came of it. A frame
/// comes each 5 ms, if `frames`.
fn killed(
    find: &(dyn Fn() -> Vec<u32> + Sync),
    frames: bool,
    enough: impl Fn(&Load) -> bool,
) -> Load {
    let (load, halt) = (Load::default(), AtomicBool::new(false));
    let short = Duration::from_millis(50);
    std::thread::scope(|scope| {
        scope.spawn(|| kills(&load, &halt, short, 10 * short, find));
        let began = Instant::now();
        while !enough(&load) && began.elapsed() < Duration::from_secs(30) {
            if frames {
                load.through.fetch_add(1, Ordering::Relaxed);
            }
            std::thread::sleep(short / 10);
        }
        halt.store(true, Ordering::Relaxed);
    });
    load
}

fn why(load: &Load) -> String {
    load.unserved.lock().unwrap().clone().unwrap_or_default()
}

#[test]
fn a_killed_worker_must_be_back_and_serve() {
    let worker = Worker::new();
    let enough = |load: &Load| load.served.load(Ordering::Relaxed) >= 2;
    let load = killed(&|| worker.find(), true, enough);
    assert!(passes(&load), "{}", why(&load));
    assert!(said(&load).contains("served again"), "{}", said(&load));

    // None is there; one that is killed and not started again, its number kept until it is
    // waited for; and one that is back, and nothing comes through it.
    let mut gone = sleeper();
    let number = gone.id();
    let failed = |load: &Load| !why(load).is_empty();
    let never = "wasn't back and serving within 0.5 s";
    for (find, frames, says) in [
        (
            &Vec::new as &(dyn Fn() -> Vec<u32> + Sync),
            true,
            "no worker was running",
        ),
        (&|| vec![number], true, never),
        (&|| worker.find(), false, never),
    ] {
        let load = killed(find, frames, failed);
        assert!(why(&load).contains(says), "{}", why(&load));
        assert!(
            !passes(&load) && said(&load).contains(says),
            "{}",
            said(&load)
        );
    }
    gone.wait().unwrap();
}

#[test]
fn it_passes_with_frames_and_each_kill_served() {
    for (through, kills, served, pass) in [
        (9, 3, 3, true),
        (0, 3, 3, false),
        (9, 0, 0, false),
        (9, 3, 2, false),
    ] {
        let load = Load::default();
        load.through.store(through, Ordering::Relaxed);
        load.kills.store(kills, Ordering::Relaxed);
        load.served.store(served, Ordering::Relaxed);
        assert_eq!(passes(&load), pass, "{through} {kills} {served}");
    }
}
