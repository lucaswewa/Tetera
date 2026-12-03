use super::*;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;

mod python;

/// Where Linux keeps `segment` by its name.
fn file(segment: &Segment) -> PathBuf {
    PathBuf::from("/dev/shm").join(segment.name())
}

#[test]
fn a_segment_is_made_zeroed_and_owned_by_its_user_alone() {
    let segment = Segment::create(4096 + 1).unwrap();
    assert_eq!(segment.bytes(), 4097);
    let mut bytes = vec![1_u8; 4097];
    segment.read(0, &mut bytes).unwrap();
    assert!(bytes.iter().all(|&b| b == 0));
    let meta = std::fs::metadata(file(&segment)).unwrap();
    assert_eq!(meta.len(), 4097);
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    assert!(
        meta.blocks() * 512 >= 4097,
        "its memory is taken as it is made: {} blocks",
        meta.blocks()
    );
}

#[test]
fn each_has_its_own_name_of_this_process() {
    let (a, b) = (Segment::create(1).unwrap(), Segment::create(1).unwrap());
    assert_ne!(a.name(), b.name());
    let of_this = format!("tetera-{}-", std::process::id());
    for segment in [&a, &b] {
        let n = segment.name().strip_prefix(&of_this).unwrap();
        assert!(n.parse::<u64>().is_ok(), "{n}");
    }
}

#[test]
fn a_name_taken_already_is_passed_over() {
    let first = Segment::create(1).unwrap();
    let n: u64 = first.name().rsplit('-').next().unwrap().parse().unwrap();
    // As a dead process of this number would leave them: the names that come next.
    let left: Vec<PathBuf> = (n + 1..n + 40)
        .map(|n| PathBuf::from(format!("/dev/shm/tetera-{}-{n}", std::process::id())))
        .filter(|path| {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .is_ok()
        })
        .collect();
    let next = Segment::create(8).unwrap();
    assert!(!left.contains(&file(&next)), "{}", next.name());
    assert!(left.iter().all(|path| path.exists()), "not its to take");
    for path in left {
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn samples_go_in_and_out_where_they_are_said_to_be() {
    let mut segment = Segment::create(16).unwrap();
    segment.write(0, &[1_u16, 2, 3]).unwrap();
    segment.write(6, &[9_u8]).unwrap();
    segment.write(8, &[0.5_f32, -2.0]).unwrap();
    let mut bytes = [0_u8; 16];
    segment.read(0, &mut bytes).unwrap();
    assert_eq!(bytes[..8], [1, 0, 2, 0, 3, 0, 9, 0]);
    let mut floats = [0.0_f32; 2];
    segment.read(8, &mut floats).unwrap();
    assert_eq!(floats, [0.5, -2.0]);
    // From an odd byte too: a copy needs no alignment.
    let mut word = [0_u16; 1];
    segment.read(1, &mut word).unwrap();
    assert_eq!(word, [0x0200]);
    // Another mapping sees the same bytes, as a worker's would.
    assert_eq!(std::fs::read(file(&segment)).unwrap(), bytes);
}

#[test]
fn a_copy_past_the_end_is_refused_and_copies_nothing() {
    let mut segment = Segment::create(10).unwrap();
    let message = |e: Error| e.message().to_owned();
    assert_eq!(
        message(segment.write(0, &[1_u16; 6]).unwrap_err()),
        "6 samples of 2 bytes from byte 0 are past a segment of 10 bytes"
    );
    assert_eq!(
        message(segment.write(10, &[1_u8]).unwrap_err()),
        "1 samples of 1 bytes from byte 10 are past a segment of 10 bytes"
    );
    let mut words = [7_u16; 2];
    assert_eq!(
        message(segment.read(7, &mut words).unwrap_err()),
        "2 samples of 2 bytes from byte 7 are past a segment of 10 bytes"
    );
    assert!(segment.read(usize::MAX, &mut words).is_err(), "wraps round");
    assert_eq!(words, [7, 7]);
    let mut bytes = [1_u8; 10];
    segment.read(0, &mut bytes).unwrap();
    assert_eq!(bytes, [0; 10]);
    // To its end, and nothing at its end, are inside it.
    segment.write(8, &[1_u16]).unwrap();
    segment.write::<u8>(10, &[]).unwrap();
}

#[test]
fn its_name_goes_when_it_drops_and_so_does_its_mapping() {
    let segment = Segment::create(1 << 20).unwrap();
    let path = file(&segment);
    let mapped = format!("{} ", path.display());
    // A mapping's line ends with its file, then "(deleted)" once its name is gone.
    let maps = || {
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        maps.lines()
            .any(|line| format!("{line} ").contains(&mapped))
    };
    assert!(path.exists() && maps());
    drop(segment);
    assert!(!path.exists() && !maps());
}

#[test]
fn one_that_cant_be_made_says_why_and_leaves_no_name() {
    let error = Segment::create(0).unwrap_err();
    assert_eq!(error.message(), "a segment of no bytes");
    // More than the machine has: refused as it is made, not as a page is touched.
    let error = Segment::create(1 << 46).unwrap_err();
    assert!(
        error
            .message()
            .starts_with("a segment of 70368744177664 bytes can't be made: "),
        "{error}"
    );
    let of_this = format!("tetera-{}-", std::process::id());
    let large = std::fs::read_dir("/dev/shm")
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(&of_this))
        .any(|e| e.metadata().is_ok_and(|m| m.len() > 1 << 40));
    assert!(!large, "its name is left");
}

#[test]
fn what_ended_processes_left_is_cleared_and_nothing_else() {
    let ours = Segment::create(4).unwrap();
    let mut ended = std::process::Command::new("true").spawn().unwrap();
    let pid = ended.id();
    ended.wait().unwrap();
    let make = |name: String| {
        let path = PathBuf::from("/dev/shm").join(name);
        std::fs::write(&path, b"x").unwrap();
        path
    };
    let left = [0, 7].map(|n| make(format!("tetera-{pid}-{n}")));
    let others = [
        make(format!("tetera-{pid}-")),
        make(format!("tetera-{pid}-7x")),
        make(format!("tetera-{pid}")),
        make(format!("tetera-x{pid}-1")),
        make(format!("other-{pid}-1")),
    ];
    assert!(clear_dead() >= 2);
    assert!(!left.iter().any(|path| path.exists()));
    assert!(others.iter().all(|path| path.exists()));
    assert!(file(&ours).exists(), "its process runs");
    for path in others {
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn a_segment_goes_to_another_thread() {
    let mut segment = Segment::create(2).unwrap();
    let segment = std::thread::spawn(move || {
        segment.write(0, &[5_u16]).unwrap();
        segment
    })
    .join()
    .unwrap();
    let mut word = [0_u16];
    segment.read(0, &mut word).unwrap();
    assert_eq!(word, [5]);
}

/// Python is run, or the test skipped.
macro_rules! python_or_skip {
    () => {
        if !python::enabled() {
            eprintln!("skipped: set TETERA_PYTHON=1 to run Python tests");
            return;
        }
    };
}

/// Maps the segments named first and second, an input and an output of the type and the shape
/// given, and copies one into the other.
const COPY: &str = "
import sys
import numpy as np
from tetera_ext import shm
given, made, dtype, *shape = sys.argv[1:]
shape = tuple(map(int, shape))
image = shm.array(given, dtype, shape)
np.copyto(shm.array(made, dtype, shape, writable=True), image)
print(int(image.flat[0]), int(image.flat[-1]))
";

#[test]
fn a_frame_of_20_megapixels_goes_to_python_and_back_unchanged() {
    python_or_skip!();
    let (width, height) = (5_472_usize, 3_648);
    let frame: Vec<u16> = (0..width * height).map(|i| (i % 65_521) as u16).collect();
    let mut given = Segment::create(frame.len() * 2).unwrap();
    let made = Segment::create(frame.len() * 2).unwrap();
    given.write(0, &frame).unwrap();
    let (h, w) = (height.to_string(), width.to_string());
    let said = python::printed(&mut python::python([
        "-c",
        COPY,
        given.name(),
        made.name(),
        "uint16",
        &h,
        &w,
    ]))
    .unwrap();
    assert_eq!(
        said,
        format!("{} {}", frame[0], frame[frame.len() - 1]),
        "what Python read"
    );
    let mut back = vec![0_u16; frame.len()];
    made.read(0, &mut back).unwrap();
    assert!(back == frame, "unchanged");
}

#[test]
fn each_kind_of_sample_goes_to_python_and_back() {
    python_or_skip!();
    fn round<T: Sample + PartialEq + std::fmt::Debug>(dtype: &str, samples: &[T], zero: T) {
        let mut given = Segment::create(size_of_val(samples)).unwrap();
        let made = Segment::create(size_of_val(samples)).unwrap();
        given.write(0, samples).unwrap();
        let args = ["-c", COPY, given.name(), made.name(), dtype, "2", "3"];
        python::printed(&mut python::python(args)).unwrap();
        let mut back = vec![zero; samples.len()];
        made.read(0, &mut back).unwrap();
        assert_eq!(back, samples, "{dtype}");
    }
    round("uint8", &[0_u8, 1, 2, 253, 254, 255], 0);
    round("float32", &[0.0_f32, -1.5, 1e30, 3.25, 7.0, 0.1], 0.0);
}

#[test]
fn python_cant_write_an_input_nor_map_past_a_segment() {
    python_or_skip!();
    let mut segment = Segment::create(4).unwrap();
    segment.write(0, &[1_u8, 2, 3, 4]).unwrap();
    let run = |code: &str| python::printed(&mut python::python(["-c", code, segment.name()]));
    let error = run("
import sys
from tetera_ext import shm
shm.array(sys.argv[1], 'uint8', (4,))[0] = 9
")
    .unwrap_err();
    assert!(error.contains("read-only"), "{error}");
    let error = run("
import sys
from tetera_ext import shm
shm.array(sys.argv[1], 'uint16', (3,))
")
    .unwrap_err();
    assert!(
        error.contains("holds 4 bytes, fewer than 6"),
        "a frame larger than its segment: {error}"
    );
    let mut bytes = [0_u8; 4];
    segment.read(0, &mut bytes).unwrap();
    assert_eq!(bytes, [1, 2, 3, 4], "as it was given");
}

#[test]
fn python_keeps_a_segments_memory_after_the_host_drops_it() {
    python_or_skip!();
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut segment = Segment::create(3).unwrap();
    segment.write(0, &[7_u8, 8, 9]).unwrap();
    let code = "
import sys
from tetera_ext import shm
image = shm.array(sys.argv[1], 'uint8', (3,))
print('mapped', flush=True)
sys.stdin.readline()
print(image.tolist(), flush=True)
";
    let mut child = python::python(["-c", code, segment.name()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    assert_eq!(lines.next().unwrap().unwrap(), "mapped");
    drop(segment);
    writeln!(child.stdin.take().unwrap()).unwrap();
    assert_eq!(lines.next().unwrap().unwrap(), "[7, 8, 9]");
    assert!(child.wait().unwrap().success());
}
