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
