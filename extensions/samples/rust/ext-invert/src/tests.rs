//! `samples.invert`, run without Tetera through the SDK's `run_in_memory`.

use super::{Invert, Params};
use tetera_ext_sdk::{Data, Node, PortType, run_in_memory};

fn params(maximum: Option<f64>) -> Params {
    Params { maximum }
}

#[test]
fn it_inverts_each_kind_of_image() {
    let u8s = Data::U8 {
        width: 2,
        height: 1,
        channels: 3,
        samples: vec![0, 1, 2, 100, 254, 255],
    };
    assert_eq!(
        run_in_memory(&Invert, params(None), &[u8s]).unwrap(),
        [Data::U8 {
            width: 2,
            height: 1,
            channels: 3,
            samples: vec![255, 254, 253, 155, 1, 0],
        }]
    );
    let u16s = Data::U16 {
        width: 1,
        height: 2,
        channels: 1,
        samples: vec![0, 4_000],
    };
    assert_eq!(
        run_in_memory(&Invert, params(Some(4_095.0)), &[u16s]).unwrap(),
        [Data::U16 {
            width: 1,
            height: 2,
            channels: 1,
            samples: vec![4_095, 95],
        }]
    );
    let floats = Data::F32 {
        width: 1,
        height: 1,
        channels: 4,
        samples: vec![0.0, 0.25, 1.0, 1.5],
    };
    assert_eq!(
        run_in_memory(&Invert, params(None), &[floats]).unwrap(),
        [Data::F32 {
            width: 1,
            height: 1,
            channels: 4,
            samples: vec![1.0, 0.75, 0.0, -0.5],
        }]
    );
}

#[test]
fn its_maximum_fits_the_samples_type() {
    let u8s = || Data::U8 {
        width: 1,
        height: 1,
        channels: 1,
        samples: vec![10],
    };
    assert_eq!(
        run_in_memory(&Invert, params(Some(300.0)), &[u8s()]).unwrap_err(),
        "`samples.invert` failed: its maximum, 300, isn't a whole number up to 255"
    );
    assert!(run_in_memory(&Invert, params(Some(7.5)), &[u8s()]).is_err());
    for bad in [0.0, -1.0, f64::NAN] {
        let why = run_in_memory(&Invert, params(Some(bad)), &[u8s()]).unwrap_err();
        assert!(
            why.starts_with("its maximum must be a positive number"),
            "{why}"
        );
    }
}

#[test]
fn it_takes_one_image() {
    let why = run_in_memory(&Invert, params(None), &[]).unwrap_err();
    assert_eq!(why, "`samples.invert` failed: it takes one input, not 0");
    let why = run_in_memory(&Invert, params(None), &[Data::Scalar(1.0)]).unwrap_err();
    assert_eq!(
        why,
        "`samples.invert` failed: it inverts images, and its input isn't one"
    );
}

#[test]
fn its_descriptor_says_its_ports_and_where_it_runs() {
    let d = Invert.descriptor();
    assert_eq!(d.id, "samples.invert");
    assert_eq!(d.inputs[0].ty, PortType::ANY_IMAGE);
    assert_eq!(d.outputs[0].follows.as_deref(), Some("image"));
    // On the CPU always, and on the GPU too when nvcc built its kernel.
    let built = crate::kernels::INVERT.is_some();
    assert_eq!((d.backends.cpu, d.backends.gpu), (true, built));
}
