use super::*;
use crate::testing::Made;
use tetera_core::ErrorKind;

/// The made-up camera, open, unplugged by `run` and plugged in again by a thread of its own
/// once its device is seen gone.
fn unplugged(made: &Arc<Made>, patience: Patience) -> Result<(Tucsen, Unplugged)> {
    let sdk: Arc<dyn Sdk> = made.clone();
    let camera = Tucsen::open(sdk.clone(), 0).unwrap();
    let back = made.clone();
    run_with(&sdk, camera, 3, patience, move || {
        made_unplugged(&back);
        Ok(())
    })
}

fn made_unplugged(made: &Arc<Made>) {
    made.unplug();
    let made = made.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        made.plug();
    });
}

/// Quick, for tests.
const QUICK: Patience = Patience {
    back: Duration::from_secs(5),
    tries: 4,
    again: Duration::from_millis(1),
};

#[test]
fn the_made_up_camera_unplugged_comes_back_and_opens_after_as_many_restarts_as_it_takes() {
    let made = Arc::new(Made::left());
    made.refuse_restarts(2);
    let (camera, u) = unplugged(&made, QUICK).unwrap();
    assert_eq!(u.tries, 3, "{u:?}");
    assert_eq!((u.before.address, u.after.address), (3, 4));
    assert!(u.gone <= u.back, "{u:?}");
    assert_eq!(made.restarts(), 1, "the refused ones not made");
    drop(camera);
}

#[test]
fn a_camera_that_wont_open_again_is_given_up_on_after_its_tries() {
    let made = Arc::new(Made::left());
    made.refuse_restarts(10);
    let e = unplugged(&made, QUICK).err().unwrap();
    assert!(
        e.to_string().contains("didn't open again in 4 tries"),
        "{e}"
    );
}

#[test]
fn a_device_that_never_goes_is_given_up_on_in_its_time() {
    let made = Arc::new(Made::left());
    let sdk: Arc<dyn Sdk> = made.clone();
    let camera = Tucsen::open(sdk.clone(), 0).unwrap();
    let patience = Patience {
        back: Duration::from_millis(100),
        ..QUICK
    };
    // Not unplugged: its device never goes.
    let e = run_with(&sdk, camera, 3, patience, || Ok(()))
        .err()
        .unwrap();
    assert_eq!(e.kind(), ErrorKind::Timeout);
    assert!(e.message().contains("didn't go in 100ms"), "{e}");
}
