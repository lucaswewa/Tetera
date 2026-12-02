//! Frames and images on the GPU (P2.03c): ABI 1's device kinds; a device input read through
//! its view, its pitch and its bytes checked as an image's on the host are; a device output
//! asked of the host, and checked; and a node saying where it runs.

use super::{DEVICE_ADDRESS, HOST, Told, read};
use crate::abi::{self, Kind, Value};
use crate::{Format, Input, NodeDescriptor, Outputs};

/// A frame or an image of `kind` on the GPU: `width × height × channels`, rows `pitch` bytes
/// apart, `len` bytes at the test's device address.
fn device(kind: Kind, size: [u32; 3], pitch: usize, len: usize) -> Value {
    let [width, height, channels] = size;
    Value {
        kind,
        channels,
        width,
        height,
        stride: pitch,
        data: DEVICE_ADDRESS as *mut u8,
        len,
        ..Value::NONE
    }
}

#[test]
fn abi_1s_device_kinds_are_its_frames_and_images_with_one_bit_more() {
    let kinds = [
        (Kind::RAW, Kind::DEVICE_RAW, 0x101),
        (Kind::U8, Kind::DEVICE_U8, 0x102),
        (Kind::U16, Kind::DEVICE_U16, 0x103),
        (Kind::F32, Kind::DEVICE_F32, 0x104),
    ];
    for (host, device, number) in kinds {
        assert_eq!(device, Kind(number));
        assert!(device.on_device() && !host.on_device());
        assert_eq!((device.on_host(), host.on_host()), (host, host));
        assert_eq!(host.on_gpu(), Some(device));
    }
    for other in [Kind::NONE, Kind::SCALAR, Kind::TABLE, Kind::DEVICE_U8] {
        assert_eq!(other.on_gpu(), None, "{other:?}");
    }
}

#[test]
fn a_device_input_is_read_with_its_format_its_address_and_its_pitch() {
    // 3 × 2 pixels of three u16 samples, 18 bytes, each row padded to 32.
    let Ok(Input::DeviceValue(image)) = read(&device(Kind::DEVICE_U16, [3, 2, 3], 32, 64)) else {
        panic!("not a device value");
    };
    assert_eq!(image.format(), Format::image(Kind::U16, 3, 2, 3));
    assert_eq!(
        (
            image.address(),
            image.pitch(),
            image.len(),
            image.is_empty()
        ),
        (DEVICE_ADDRESS, 32, 64, false)
    );
    assert_eq!(image.format().sample_size(), Ok(2));
    let raw = Value {
        bayer: abi::bayer::GRBG,
        bits: 12,
        ..device(Kind::DEVICE_RAW, [4, 2, 1], 8, 16)
    };
    let Ok(Input::DeviceValue(mosaic)) = read(&raw) else {
        panic!("not a device value");
    };
    assert_eq!(mosaic.format(), Format::raw(4, 2, abi::bayer::GRBG, 12));
}

#[test]
fn a_device_input_whose_pitch_or_bytes_dont_fit_its_size_is_refused() {
    let at = |address: u64, value: Value| Value {
        data: address as *mut u8,
        ..value
    };
    let cases = [
        (
            device(Kind::DEVICE_U8, [4, 2, 1], 3, 8),
            "its stride, 3 bytes, isn't whole samples of a row of 4",
        ),
        (
            device(Kind::DEVICE_F32, [2, 2, 1], 6, 16),
            "its stride, 6 bytes, isn't whole samples of a row of 8",
        ),
        (
            device(Kind::DEVICE_U16, [4, 2, 1], 9, 32),
            "its stride, 9 bytes, isn't whole samples of a row of 8",
        ),
        (
            device(Kind::DEVICE_U8, [4, 3, 1], 8, 16),
            "it holds 16 bytes, fewer than its 20",
        ),
        (device(Kind::DEVICE_U8, [0, 3, 1], 8, 16), "it is 0 × 3"),
        (
            device(Kind::DEVICE_U8, [4, 2, 2], 8, 16),
            "it has 2 channels",
        ),
        (
            device(Kind::DEVICE_RAW, [2, 2, 1], 4, 8),
            "its sites have 0 significant bits",
        ),
        (
            device(Kind(Kind::DEVICE | 5), [1, 1, 1], 8, 8),
            "its kind is 5, no frame or image",
        ),
        (
            at(0, device(Kind::DEVICE_U8, [4, 2, 1], 4, 8)),
            "its samples aren't where an image of its type can be",
        ),
        (
            at(
                DEVICE_ADDRESS + 2,
                device(Kind::DEVICE_F32, [1, 1, 1], 4, 4),
            ),
            "its samples aren't where an image of its type can be",
        ),
    ];
    for (value, why) in cases {
        assert_eq!(read(&value).unwrap_err(), why, "{value:?}");
    }
}

#[test]
fn a_device_output_is_asked_of_the_host_and_checked() {
    let mut said = Told::default();
    {
        // SAFETY: the test's host table is static, and `said` outlives the outputs.
        let mut outputs = unsafe { Outputs::new(&HOST, (&raw mut said).cast()) };
        let image = outputs
            .device(0, Format::image(Kind::F32, 5, 3, 4))
            .unwrap();
        assert_eq!(image.format(), Format::image(Kind::F32, 5, 3, 4));
        assert_eq!((image.pitch(), image.len()), (80, 240));
        let mosaic = outputs
            .device(1, Format::raw(2, 2, abi::bayer::BGGR, 10))
            .unwrap();
        assert_eq!(mosaic.format(), Format::raw(2, 2, abi::bayer::BGGR, 10));
        assert_eq!(
            outputs
                .device(2, Format::image(Kind::SCALAR, 1, 1, 1))
                .unwrap_err(),
            "output 2: its kind is 5, no frame or image"
        );
        assert_eq!(
            outputs
                .device(3, Format::image(Kind::U8, 1, 1, 2))
                .unwrap_err(),
            "output 3: it has 2 channels"
        );
    }
    let asked: Vec<(usize, Kind)> = said.outputs.iter().map(|(i, v, _)| (*i, v.kind)).collect();
    assert_eq!(asked, [(0, Kind::DEVICE_F32), (1, Kind::DEVICE_RAW)]);

    let mut wider = Told {
        wider: true,
        ..Told::default()
    };
    // SAFETY: as above.
    let mut outputs = unsafe { Outputs::new(&HOST, (&raw mut wider).cast()) };
    assert_eq!(
        outputs
            .device(0, Format::image(Kind::U8, 2, 2, 1))
            .unwrap_err(),
        "the host made output 0 other than asked"
    );
}

#[test]
fn a_node_says_whether_it_runs_on_the_cpu_the_gpu_or_both() {
    let backends = |d: NodeDescriptor| {
        let item = crate::Item::node(d, serde_json::json!({ "type": "object" }));
        serde_json::to_value(item).unwrap()["backends"].clone()
    };
    let d = || NodeDescriptor::new("test.where", "Runs somewhere.");
    assert_eq!(
        backends(d()),
        serde_json::json!({ "cpu": true, "cuda": false })
    );
    assert_eq!(
        backends(d().on_gpu()),
        serde_json::json!({ "cpu": true, "cuda": true })
    );
    assert_eq!(
        backends(d().on_gpu_alone()),
        serde_json::json!({ "cpu": false, "cuda": true })
    );
}
