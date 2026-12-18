use super::*;
use crate::sdk::{MICHROME_20, VENDOR};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicU64, Ordering};

/// Made-up `/sys` and `/dev` trees of the test's own, removed when it drops.
struct Trees(PathBuf);

impl Trees {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("tetera-tucsen-usb-{}-{n}", std::process::id()));
        std::fs::create_dir_all(root.join("sys")).unwrap();
        std::fs::create_dir_all(root.join("dev")).unwrap();
        Self(root)
    }

    fn sys(&self) -> PathBuf {
        self.0.join("sys")
    }

    fn dev(&self) -> PathBuf {
        self.0.join("dev")
    }

    /// A device `name` with these ids at `bus`/`address` and `speed`, as `/sys` has it, and
    /// its node, if `node`.
    fn device(&self, name: &str, ids: (&str, &str), at: (u32, u32), speed: &str, node: bool) {
        let dir = self.sys().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, text) in [
            ("idVendor", ids.0.to_string()),
            ("idProduct", ids.1.to_string()),
            ("busnum", at.0.to_string()),
            ("devnum", at.1.to_string()),
            ("speed", speed.to_string()),
            ("product", "20MP USB3.0 camera".to_string()),
        ] {
            std::fs::write(dir.join(file), format!("{text}\n")).unwrap();
        }
        if node {
            let folder = self.dev().join(format!("{:03}", at.0));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("{:03}", at.1)), "").unwrap();
        }
    }
}

impl Drop for Trees {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn camera(trees: &Trees) -> Vec<UsbDevice> {
    find(&trees.sys(), &trees.dev(), VENDOR, MICHROME_20)
}

#[test]
fn the_camera_is_found_by_its_ids_among_others() {
    let trees = Trees::new();
    trees.device("usb2", ("1d6b", "0003"), (2, 1), "10000", true);
    trees.device("2-1", ("5453", "ec0b"), (2, 2), "5000", true);
    trees.device("2-2", ("5453", "e422"), (2, 3), "5000", true);
    // An interface of the camera's, which has no ids of its own.
    std::fs::create_dir_all(trees.sys().join("2-1:1.0")).unwrap();
    let found = camera(&trees);
    assert_eq!(found.len(), 1, "{found:?}");
    let it = &found[0];
    assert_eq!((it.name.as_str(), it.bus, it.address), ("2-1", 2, 2));
    assert_eq!(it.speed_mbps, Some(5000));
    assert_eq!(it.product.as_deref(), Some("20MP USB3.0 camera"));
    assert_eq!(it.node, trees.dev().join("002").join("002"));
    assert_eq!(access(&it.node), Access::Open);
}

#[test]
fn ids_are_read_as_hex_whatever_their_case() {
    let trees = Trees::new();
    trees.device("3-4", ("5453", "EC0B"), (3, 12), "480", false);
    let found = camera(&trees);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].node, trees.dev().join("003").join("012"));
    assert_eq!(found[0].speed_mbps, Some(480), "on a USB 2 port");
    assert_eq!(access(&found[0].node), Access::Missing, "no node made");
}

#[test]
fn no_camera_attached_is_none_found() {
    let trees = Trees::new();
    trees.device("usb1", ("1d6b", "0002"), (1, 1), "480", true);
    assert!(camera(&trees).is_empty());
    assert!(find(&trees.0.join("nowhere"), &trees.dev(), VENDOR, MICHROME_20).is_empty());
}

#[test]
fn a_device_whose_numbers_cant_be_read_is_passed_over() {
    let trees = Trees::new();
    trees.device("2-1", ("5453", "ec0b"), (2, 2), "1.5", true);
    std::fs::write(trees.sys().join("2-1/devnum"), "two\n").unwrap();
    assert!(camera(&trees).is_empty());
    trees.device("2-3", ("5453", "ec0b"), (2, 4), "1.5", true);
    assert_eq!(
        camera(&trees)[0].speed_mbps,
        Some(1),
        "a low speed's fraction dropped"
    );
}

#[test]
fn two_cameras_come_in_their_names_order() {
    let trees = Trees::new();
    trees.device("4-1", ("5453", "ec0b"), (4, 2), "5000", true);
    trees.device("2-1", ("5453", "ec0b"), (2, 2), "5000", true);
    let names: Vec<String> = camera(&trees).into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["2-1", "4-1"]);
}

#[test]
fn a_node_that_isnt_the_users_is_denied() {
    let trees = Trees::new();
    trees.device("2-1", ("5453", "ec0b"), (2, 2), "5000", true);
    let node = camera(&trees)[0].node.clone();
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(
        access(&node),
        Access::Denied,
        "read-only, as root's would be to others"
    );
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(access(&node), Access::Open);
    let folder = trees.dev().join("002");
    assert!(
        matches!(access(&folder), Access::Failed(_)),
        "a folder isn't a node"
    );
}

#[test]
fn the_camera_is_plugged_in_where_its_device_is_and_not_once_it_has_gone() {
    let trees = Trees::new();
    assert_eq!(plugged(&trees.sys()), None, "none attached");
    trees.device("1-1", ("046d", "c52b"), (1, 2), "12", false);
    trees.device("2-1", ("5453", "ec0b"), (2, 3), "5000", true);
    let at = |bus, address| Some(crate::sdk::UsbAddress { bus, address });
    assert_eq!(plugged(&trees.sys()), at(2, 3));
    // Detached, then attached again: a new address.
    std::fs::remove_dir_all(trees.sys().join("2-1")).unwrap();
    assert_eq!(plugged(&trees.sys()), None);
    trees.device("2-1", ("5453", "ec0b"), (2, 4), "5000", true);
    assert_eq!(plugged(&trees.sys()), at(2, 4));
}
