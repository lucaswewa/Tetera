use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder of the test's own, removed when it drops.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("tetera-tucsen-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const KIT_CONFIG: &str = "# Vital Product Data\n\n<VPD>\n\n5453  E422\t    FL 9BW\n\
                          0547  A008          ISH130\n# 5453 EC0B commented out\n</VPD>\n\
                          5453  EC0B  after the list\n";

#[test]
fn the_sdk_unnamed_is_refused_saying_what_to_set() {
    for value in [None, Some(OsString::new())] {
        let e = sdk_dir(value).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::NotFound);
        assert!(e.message().contains("`TETERA_TUCSEN_SDK` isn't set"), "{e}");
        assert!(e.message().contains("libTUCam.so.1"), "{e}");
    }
}

#[test]
fn a_folder_without_the_kits_libraries_is_refused_naming_the_one_missing() {
    let scratch = Scratch::new();
    let e = sdk_dir(Some(scratch.0.clone().into())).unwrap_err();
    assert!(e.message().contains("has no `libTUCam.so.1`"), "{e}");
    scratch.file(LIBRARY, "");
    let e = sdk_dir(Some(scratch.0.clone().into())).unwrap_err();
    assert!(e.message().contains("has no `libphxapi-x86_64.so`"), "{e}");
    scratch.file(GRABBER, "");
    assert_eq!(sdk_dir(Some(scratch.0.clone().into())).unwrap(), scratch.0);
}

#[test]
fn no_configuration_is_refused_saying_to_run_the_kits_installer() {
    let scratch = Scratch::new();
    let e = check_config(&scratch.0.join("tuusb.conf"), VENDOR, MICHROME_20).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert!(e.message().contains("run the kit's `install.sh`"), "{e}");
}

#[test]
fn a_configuration_without_the_camera_in_its_list_is_refused_saying_what_to_add() {
    let scratch = Scratch::new();
    let path = scratch.file("tuusb.conf", KIT_CONFIG);
    let e = check_config(&path, VENDOR, MICHROME_20).unwrap_err();
    assert!(
        e.message().contains("doesn't list the camera `5453 EC0B`"),
        "{e}"
    );
    assert!(
        e.message()
            .contains("add the line `5453  EC0B          MIchrome 20`"),
        "{e}"
    );
    assert!(check_config(&path, VENDOR, 0xe422).is_ok());
    assert!(check_config(&path, 0x0547, 0xa008).is_ok());
}

#[test]
fn the_list_is_read_between_its_tags_case_and_spacing_aside() {
    let text = "5453 1111 before\n  <vpd>  \n5453\tec0b\tMIchrome 20\nnot ids\n</vpd>\n";
    assert_eq!(
        listed(text).collect::<Vec<_>>(),
        vec![(VENDOR, MICHROME_20)]
    );
    assert_eq!(
        listed("<VPD>\n5453 EC0B\n").count(),
        1,
        "a list left open runs to the end"
    );
    assert_eq!(listed("5453 EC0B\n").count(), 0, "no list, no cameras");
}

#[test]
fn a_code_with_its_top_bit_set_is_an_error_naming_it_and_its_kind() {
    assert!(Code::SUCCESS.check("TUCAM_Api_Init").is_ok());
    assert!(
        Code(0x0000_0002).ok(),
        "any value with the top bit clear succeeded"
    );
    let e = Code(0x8000_0105).check("TUCAM_Dev_Open").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert_eq!(
        e.message(),
        "the SDK's TUCAM_Dev_Open returned 0x80000105, NO_CAMERA"
    );
    for (code, kind) in [
        (Code::TIMEOUT, ErrorKind::Timeout),
        (Code::NOT_SUPPORT, ErrorKind::InvalidArgument),
        (Code(0x8000_0202), ErrorKind::Busy),
        (Code(0x8000_0207), ErrorKind::Cancelled),
        (Code(0x8000_020B), ErrorKind::Hardware),
        (Code(0x8000_0999), ErrorKind::Hardware),
    ] {
        assert_eq!(code.check("a call").unwrap_err().kind(), kind, "{code:?}");
    }
    assert_eq!(Code(0x8000_0999).name(), "unnamed");
    assert_eq!(Code::TIMEOUT.name(), "TIMEOUT");
    assert_eq!(Code::SUCCESS.name(), "SUCCESS");
}

/// A kit `name` under `home`'s `sdk/tucam`, with these of its two libraries.
fn kit(home: &Path, name: &str, libraries: &[&str]) -> PathBuf {
    let dir = home.join(KITS).join(name).join("sdk");
    std::fs::create_dir_all(&dir).unwrap();
    for library in libraries {
        std::fs::write(dir.join(library), "").unwrap();
    }
    dir
}

#[test]
fn the_sdk_is_where_its_variable_says_before_the_home() {
    let home = Scratch::new();
    let named = Scratch::new();
    kit(&home.0, "ubuntu18.04_20240628", &[LIBRARY, GRABBER]);
    named.file(LIBRARY, "");
    named.file(GRABBER, "");
    assert_eq!(
        locate(Some(named.0.clone().into()), Some(&home.0)).unwrap(),
        named.0
    );
    let e = locate(Some(home.0.clone().into()), Some(&home.0)).unwrap_err();
    assert!(
        e.message().contains("has no `libTUCam.so.1`"),
        "a wrong variable isn't passed over: {e}"
    );
}

#[test]
fn unset_the_sdk_is_the_last_whole_kit_under_the_home() {
    let home = Scratch::new();
    kit(&home.0, "ubuntu16.04_20200101", &[LIBRARY, GRABBER]);
    let newer = kit(&home.0, "ubuntu18.04_20240628", &[LIBRARY, GRABBER]);
    kit(&home.0, "ubuntu20.04_20250101", &[LIBRARY]);
    std::fs::write(home.0.join(KITS).join("readme"), "").unwrap();
    assert_eq!(locate(None, Some(&home.0)).unwrap(), newer);
    assert_eq!(
        locate(Some(OsString::new()), Some(&home.0)).unwrap(),
        newer,
        "empty is unset"
    );
}

#[test]
fn no_kit_anywhere_is_refused_saying_where_to_put_one() {
    let home = Scratch::new();
    kit(&home.0, "half", &[GRABBER]);
    for home in [Some(home.0.as_path()), None] {
        let e = locate(None, home).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::NotFound);
        assert!(e.message().contains("no kit is under `~/sdk/tucam`"), "{e}");
        assert!(e.message().contains("or set `TETERA_TUCSEN_SDK`"), "{e}");
    }
}

#[test]
fn the_sdks_version_is_the_first_four_numbers_its_library_carries() {
    let dir = Scratch::new();
    let mut bytes = b"\x7fELF\0libpng version 1.6.34\x001.6.34\0v2.0.7.0\0".to_vec();
    bytes.extend_from_slice(b"1.2.3\0\xff\xfe2.0.7.0\0\0 2.0.8.0\x002.0.7.0\0LIBTIFF 4.0.2\0");
    std::fs::write(dir.0.join(LIBRARY), &bytes).unwrap();
    assert_eq!(version(&dir.0).as_deref(), Some("2.0.7.0"));
    std::fs::write(dir.0.join(LIBRARY), b"1.2.3.4.5\0..1.2\x0012345.1.1.1\0").unwrap();
    assert_eq!(
        version(&dir.0),
        None,
        "five parts, empty parts, a part too long"
    );
    assert_eq!(version(&dir.0.join("nowhere")), None);
}
