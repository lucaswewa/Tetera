//! The node, run without Tetera.

use super::{Gain, Params};
use tetera_ext_sdk::{Data, run_in_memory};

fn image(samples: &[u8]) -> Data {
    Data::U8 {
        width: 2,
        height: 2,
        channels: 1,
        samples: samples.to_vec(),
    }
}

fn run(gain: f64, samples: &[u8]) -> Result<Vec<Data>, String> {
    run_in_memory(&Gain, Params { gain }, &[image(samples)])
}

#[test]
fn each_sample_is_multiplied() {
    let out = run(2.0, &[0, 10, 100, 200]).unwrap();
    assert_eq!(out, [image(&[0, 20, 200, 255])]);
}

#[test]
fn a_gain_below_0_is_refused() {
    let why = run(-1.0, &[0; 4]).unwrap_err();
    assert!(why.contains("its gain is 0 or more, not -1"), "{why}");
}
