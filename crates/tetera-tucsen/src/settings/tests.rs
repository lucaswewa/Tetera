use super::*;
use crate::testing::Made;

/// The setting named `name`, as the open read it, said.
fn said(read: &[Read], name: &str) -> String {
    read.iter()
        .find(|r| r.setting.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
        .to_string()
}

/// What Tetera wants `setting` to be on `made`'s camera, as the camera's range is now.
fn wanted(made: &Made, camera: Handle, setting: Setting) -> f64 {
    match setting.want {
        Want::Value(v) => v,
        Want::Default => range(made, camera, setting.knob).unwrap().default,
        Want::Most => range(made, camera, setting.knob).unwrap().most,
    }
}

#[test]
fn a_camera_left_as_another_program_left_it_is_set_as_tetera_says() {
    let made = Made::left();
    let camera = made.open(0).unwrap();
    let read = apply(&made, camera).unwrap();
    assert_eq!(read.len(), AT_OPEN.len());
    for r in &read {
        let Some((_, now)) = r.values else {
            assert_eq!(made.value(r.setting.knob), None, "{r}");
            continue;
        };
        assert_eq!(now, wanted(&made, camera, r.setting), "{r}");
        assert_eq!(made.value(r.setting.knob), Some(now), "{r}");
    }
    // What it was left with, put right and said.
    for line in [
        "the mode: 0, was 2",
        "the bit depth: 16, was 8",
        "automatic exposure: 0, was 1",
        "automatic white balance: 0, was 2",
        "the horizontal flip: 0, was 1",
        "gamma: 128, was 200",
        "contrast: 32, was 33",
        "sharpness: 0, was 60",
        "red's gain: 256, was 700",
        "green's gain: 256",
        "blue's gain: 256, was 465",
        // Automatic exposure turned off leaves the gain at 0, as the real camera does.
        "the gain: 30, was 0",
        // Off already: the mode's change turned it off, as the real camera's does (P5.03a‴).
        "the ROI: 0",
        // At 16 bits, the levels are 16 bits': none at 0 to 65,535.
        "the levels' black: 0",
        "the levels' white: 65535",
        "flat-field correction: 0",
        "enhancement: not offered",
        "denoising: not offered",
    ] {
        let name = line.split(':').next().unwrap();
        assert_eq!(said(&read, name), line);
    }
    // The exposure's default is mode 0's at 16 bits: the mode and the depth come before it.
    assert_eq!(
        said(&read, "the exposure"),
        "the exposure: 30.617777436971664, was 0.03688888929900713"
    );
    // Off, the ROI reads as the mode's whole frame.
    let roi = made.roi(camera).unwrap();
    assert_eq!((roi.enabled, roi.width, roi.height), (0, 5472, 3648));
}

#[test]
fn an_roi_left_on_in_the_first_mode_is_turned_off() {
    let made = Made::michrome();
    made.put(Knob::Roi, 1.0);
    let camera = made.open(0).unwrap();
    let read = apply(&made, camera).unwrap();
    assert_eq!(said(&read, "the ROI"), "the ROI: 0, was 1");
    assert_eq!(made.roi_now().enabled, 0);
}

#[test]
fn a_setting_as_tetera_wants_it_is_read_and_not_set() {
    // Flat-field correction refuses to be set, as the real camera's does without a flat; it
    // reads 0, as Tetera wants it, so it isn't set, and the open goes on.
    let made = Made::michrome();
    let camera = made.open(0).unwrap();
    let read = apply(&made, camera).unwrap();
    let set: Vec<&str> = made
        .sets()
        .iter()
        .map(|(knob, _)| AT_OPEN.iter().find(|s| s.knob == *knob).unwrap().name)
        .collect();
    assert_eq!(
        set,
        [
            "the bit depth",
            "automatic exposure",
            "automatic white balance",
            "gamma",
            "contrast",
            "sharpness",
            "red's gain",
            "blue's gain",
            "the gain",
            "the exposure",
        ]
    );
    let changed: Vec<&str> = read
        .iter()
        .filter(|r| r.changed())
        .map(|r| r.setting.name)
        .collect();
    assert_eq!(changed, set);
    assert_eq!(
        said(&read, "flat-field correction"),
        "flat-field correction: 0"
    );
    // Opened again, nothing to set.
    let again = apply(&made, camera).unwrap();
    assert_eq!(made.sets().len(), set.len());
    assert!(again.iter().all(|r| !r.changed()));
}

#[test]
fn a_setting_that_doesnt_hold_refuses_the_open_by_its_name() {
    let mut refused = 0;
    for setting in AT_OPEN {
        let mut made = Made::left();
        made.refused = None;
        made.stuck = Some(setting.knob);
        let camera = made.open(0).unwrap();
        if made.value(setting.knob).is_none() {
            continue;
        }
        // The settings before it set, so its range is the one it is set in; then it is
        // left at an end of its range that isn't what Tetera wants.
        for earlier in AT_OPEN.iter().take_while(|s| s.knob != setting.knob) {
            set(&made, camera, *earlier).unwrap();
        }
        let want = wanted(&made, camera, *setting);
        let (least, most) = match setting.knob {
            Knob::Capability(id) => {
                let r = made.capability_range(camera, id).unwrap();
                (f64::from(r.min), f64::from(r.max))
            }
            Knob::Property(id, channel) => {
                let r = made.property_range(camera, id, channel).unwrap();
                (r.min, r.max)
            }
            Knob::Roi => (0.0, 1.0),
        };
        if least == most {
            continue; // The pixel clock: one value, and nothing else to leave it at.
        }
        let other = if want == most { least } else { most };
        made.put(setting.knob, other);

        let e = set(&made, camera, *setting).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Hardware);
        assert_eq!(
            e.message(),
            format!(
                "the camera's {} reads {other} where Tetera set {want}: Tetera won't use the \
                 camera set otherwise",
                setting.name.strip_prefix("the ").unwrap_or(setting.name)
            )
        );
        refused += 1;
    }
    // Each the made-up camera offers, 26 capabilities, 21 properties and the ROI, but the
    // pixel clock.
    assert_eq!(refused, 47);
}

#[test]
fn a_setting_the_sdk_wont_set_refuses_the_open_saying_why() {
    let mut made = Made::left();
    made.refused = Some(Knob::Property(p::GAMMA, 0));
    let camera = made.open(0).unwrap();
    let e = apply(&made, camera).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert!(e.message().contains("NO_RESOURCE"), "{}", e.message());
    assert_eq!(
        e.contexts().collect::<Vec<_>>(),
        ["setting the camera's gamma to 128"]
    );
}

#[test]
fn a_range_that_cant_be_read_stops_the_open_saying_which() {
    let mut made = Made::left();
    made.broken = Some(Knob::Capability(c::FLIP_VERTICAL));
    let camera = made.open(0).unwrap();
    let e = apply(&made, camera).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(
        e.contexts().collect::<Vec<_>>(),
        ["reading the range of the camera's vertical flip"]
    );
}

#[test]
fn a_property_read_back_within_half_its_step_holds() {
    let gamma = Knob::Property(p::GAMMA, 0);
    let mut made = Made::left();
    made.skew = Some((gamma, 0.4));
    let camera = made.open(0).unwrap();
    let read = apply(&made, camera).unwrap();
    assert_eq!(said(&read, "gamma"), "gamma: 128.4, was 200.4");

    let mut made = Made::left();
    made.skew = Some((gamma, 0.6));
    let camera = made.open(0).unwrap();
    let e = apply(&made, camera).unwrap_err();
    assert!(
        e.message()
            .starts_with("the camera's gamma reads 128.6 where Tetera set 128"),
        "{}",
        e.message()
    );
    // A capability is its value exactly, and a value read off by its rounding doesn't hold.
    let made = Made::left();
    let camera = made.open(0).unwrap();
    let range = |knob| {
        let r = range(&made, camera, knob).unwrap();
        (r.default, r.most, r.within)
    };
    assert_eq!(range(Knob::Capability(c::BIT_DEPTH)), (8.0, 16.0, 0.0));
    assert_eq!(
        range(Knob::Property(p::POWER_FREQUENCY, 0)),
        (50.0, 60.0, 5.0)
    );
    assert_eq!(range(Knob::Roi), (0.0, 1.0, 0.0));
}
