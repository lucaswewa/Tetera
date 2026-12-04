//! `fixture.leak`, run without Tetera through the SDK's `run_in_memory`.

use super::{Leak, Params};
use tetera_ext_sdk::{Data, run_in_memory};

#[test]
fn it_gives_its_image_as_it_is() {
    let image = Data::U8 {
        width: 2,
        height: 2,
        channels: 1,
        samples: vec![0, 7, 200, 255],
    };
    let given = run_in_memory(&Leak, Params {}, std::slice::from_ref(&image)).unwrap();
    assert_eq!(given, [image]);
}

#[test]
fn it_takes_only_8_bit_images() {
    let image = Data::U16 {
        width: 1,
        height: 1,
        channels: 1,
        samples: vec![4_000],
    };
    assert!(run_in_memory(&Leak, Params {}, &[image]).is_err());
}
