use super::*;
use crate::testing::Scratch;
use tetera_core::ErrorKind;

#[test]
fn the_sdk_is_initialised_by_its_first_user_and_closed_by_its_last() {
    let mut inits = Inits::default();
    let (mut opened, mut closed) = (0, 0);
    inits
        .acquire(|| {
            opened += 1;
            Ok(())
        })
        .unwrap();
    inits.acquire(|| panic!("initialised twice")).unwrap();
    assert_eq!((inits.users(), opened), (2, 1));
    inits.release(|| closed += 1);
    assert_eq!((inits.users(), closed), (1, 0), "a user still holds it");
    inits.release(|| closed += 1);
    assert_eq!((inits.users(), closed), (0, 1));
    // Once closed, the next user initialises it again.
    inits
        .acquire(|| {
            opened += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!((inits.users(), opened), (1, 2));
}

#[test]
fn an_sdk_that_doesnt_initialise_has_no_user() {
    let mut inits = Inits::default();
    let e = inits
        .acquire(|| Err(Error::hardware("TUCAM_Api_Init: NO_CAMERA")))
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(inits.users(), 0);
    let mut tried = false;
    inits
        .acquire(|| {
            tried = true;
            Ok(())
        })
        .unwrap();
    assert!(tried, "the next user tries again");
}

#[test]
fn a_second_camera_is_refused_while_one_is_open() {
    let mut opened = Opened::default();
    let first = opened.admit(2, || Ok("first")).unwrap();
    assert_eq!(first, Handle(1));
    let e = opened
        .admit(2, || panic!("the SDK isn't asked"))
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy);
    assert!(
        e.message()
            .contains("camera 1 is open already, of the 2 the SDK found"),
        "{e}"
    );
    assert_eq!(*opened.get(first).unwrap(), "first");
    // Closed, another opens, by a new number: the old one stays closed.
    assert_eq!(opened.remove(first).unwrap(), "first");
    let second = opened.admit(2, || Ok("second")).unwrap();
    assert_eq!(second, Handle(2));
    for e in [
        opened.get(first).unwrap_err(),
        opened.remove(first).unwrap_err(),
    ] {
        assert_eq!(e.kind(), ErrorKind::InvalidArgument);
        assert_eq!(e.message(), "no camera 1 is open");
    }
    assert_eq!(opened.drain(), [(second, "second")]);
    assert!(opened.get(second).is_err());
}

#[test]
fn a_camera_that_doesnt_open_takes_no_number() {
    let mut opened: Opened<&str> = Opened::default();
    let e = opened
        .admit(1, || Err(Error::hardware("TUCAM_Dev_Open: BUSY")))
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(opened.admit(1, || Ok("now")).unwrap(), Handle(1));
}

#[test]
fn versions_compare_by_their_four_numbers() {
    assert_eq!(at_least("2.0.7.0", MIN_VERSION), Some(true));
    assert_eq!(at_least("2.0.10.0", "2.0.7.0"), Some(true), "as numbers");
    assert_eq!(at_least("3.0.0.0", "2.0.7.0"), Some(true));
    assert_eq!(at_least("2.0.6.9", "2.0.7.0"), Some(false));
    assert_eq!(at_least("1.9.9.99", "2.0.7.0"), Some(false));
    for bad in ["2.0.7", "2.0.7.0.1", "2.0.x.0", ""] {
        assert_eq!(at_least(bad, MIN_VERSION), None, "{bad}");
    }
}

/// A kit folder whose library carries `version`, and nothing that loads.
fn kit(scratch: &Scratch, version: &[u8]) -> PathBuf {
    let mut bytes = b"\x7fELF\0libpng version 1.6.34\0".to_vec();
    bytes.extend_from_slice(version);
    std::fs::write(scratch.0.join(LIBRARY), bytes).unwrap();
    std::fs::write(scratch.0.join(GRABBER), b"").unwrap();
    scratch.0.clone()
}

#[test]
fn a_kit_older_than_the_spikes_is_refused_before_it_loads() {
    let scratch = Scratch::new();
    let dir = kit(&scratch, b"\x002.0.6.3\0");
    let e = Kit::shared(&dir, &scratch.0).err().unwrap();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert!(
        e.message()
            .contains("is 2.0.6.3, older than 2.0.7.0, the oldest Tetera drives"),
        "{e}"
    );
}

#[test]
fn a_kit_without_a_version_is_refused_before_it_loads() {
    let scratch = Scratch::new();
    let dir = kit(&scratch, b"no version here");
    let e = Kit::shared(&dir, &scratch.0).err().unwrap();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert!(
        e.message().contains("has no version Tetera can read"),
        "{e}"
    );
    let e = Kit::shared(&scratch.0.join("nowhere"), &scratch.0)
        .err()
        .unwrap();
    assert!(
        e.message().contains("has no version Tetera can read"),
        "{e}"
    );
}

#[test]
fn the_sdks_text_ends_at_its_nul_or_its_buffer() {
    let mut buffer = [0 as c_char; 8];
    for (i, b) in b"2.0.7\0xy".iter().enumerate() {
        buffer[i] = *b as c_char;
    }
    assert_eq!(text_of(&buffer), "2.0.7");
    let full = [b'a' as c_char; 4];
    assert_eq!(text_of(&full), "aaaa");
}
