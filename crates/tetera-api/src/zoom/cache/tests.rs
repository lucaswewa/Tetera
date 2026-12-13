//! P3.03a′: what deep zoom keeps. The cache's order and limit; blocks by their bytes; tiles
//! as files, written whole, removed when dropped, and the folder emptied at the start; and the
//! limits by default.

use super::{Blocks, Lru, Tiles, ZoomLimits};
use crate::tests::Scratch;
use std::sync::Arc;
use tetera_store::{Pixels, Region};

#[test]
fn a_cache_keeps_within_its_limit_dropping_the_least_lately_used_first() {
    let mut cache: Lru<u32, &str> = Lru::new(10);
    assert!(cache.is_empty());
    assert_eq!(cache.put(1, "a", 4), Vec::<&str>::new());
    assert_eq!(cache.put(2, "b", 4), Vec::<&str>::new());
    assert!(!cache.is_empty());
    assert_eq!((cache.used(), cache.len()), (8, 2));
    // 1 used since 2 was kept: 2 is dropped for 3.
    assert_eq!(cache.get(&1), Some("a"));
    assert_eq!(cache.put(3, "c", 4), ["b"]);
    assert_eq!(cache.get(&2), None);
    assert_eq!((cache.used(), cache.len()), (8, 2));
    // Larger than the limit: not kept, and nothing dropped for it.
    assert_eq!(cache.put(4, "d", 11), ["d"]);
    assert_eq!((cache.used(), cache.len()), (8, 2));
    // Kept again: its old value goes, and the limit is reached exactly.
    assert_eq!(cache.put(1, "a2", 6), ["a"]);
    assert_eq!((cache.used(), cache.get(&1)), (10, Some("a2")));
    // 3 is the least lately used.
    assert_eq!(cache.put(5, "e", 1), ["c"]);
    assert_eq!((cache.used(), cache.len()), (7, 2));
    // More than one dropped at once, the oldest first.
    assert_eq!(cache.get(&5), Some("e"));
    assert_eq!(cache.put(6, "f", 10), ["a2", "e"]);
    assert_eq!(cache.remove(&6), Some("f"));
    assert_eq!(cache.remove(&6), None);
    assert!(cache.is_empty());
    assert_eq!(cache.used(), 0);
}

#[test]
fn blocks_are_kept_by_their_bytes() {
    let block = |sample: Pixels| {
        Arc::new(Region {
            size: [3, 2],
            channels: 3,
            planes: sample,
        })
    };
    let blocks = Blocks::new(100);
    blocks.put(("a".into(), 1, [0, 0]), block(Pixels::U16(vec![0; 18])));
    assert_eq!(blocks.used(), 36);
    blocks.put(("a".into(), 1, [1, 0]), block(Pixels::F32(vec![0.0; 18])));
    let key = ("a".into(), 1, [0, 0]);
    assert!(blocks.get(&key).is_none(), "dropped for the second");
    assert_eq!(blocks.used(), 72);
    blocks.put(key.clone(), block(Pixels::U8(vec![7; 18])));
    assert_eq!(blocks.used(), 90);
    assert_eq!(blocks.get(&key).unwrap().planes, Pixels::U8(vec![7; 18]));
}

#[test]
fn tiles_are_files_written_whole_and_removed_when_dropped_and_emptied_at_the_start() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("zoom");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("7.jpg"), b"an earlier server's").unwrap();
    let tiles = Tiles::open(&dir, 250).unwrap();
    let files = || {
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(files(), Vec::<String>::new(), "emptied");

    let key = |n: u32| ("a".to_owned(), [n.into(); 3], 4, [n, 0]);
    tiles.put(key(1), &[1; 100]).unwrap();
    tiles.put(key(2), &[2; 100]).unwrap();
    assert_eq!(files(), ["0.jpg", "1.jpg"]);
    assert_eq!(tiles.get(&key(1)), Some(vec![1; 100]));
    // 2 is the least lately used, and goes with its file.
    tiles.put(key(3), &[3; 100]).unwrap();
    assert_eq!(files(), ["0.jpg", "2.jpg"]);
    assert_eq!((tiles.get(&key(2)), tiles.used()), (None, 200));
    // A file taken away by hand is a tile no longer kept.
    std::fs::remove_file(dir.join("2.jpg")).unwrap();
    assert_eq!((tiles.get(&key(3)), tiles.used()), (None, 100));
    // One larger than the limit isn't kept, and leaves no file.
    tiles.put(key(4), &[4; 300]).unwrap();
    assert_eq!(
        (tiles.get(&key(4)), files()),
        (None, vec!["0.jpg".to_owned()])
    );
    // Kept again, its file is a new one, and the old goes.
    tiles.put(key(1), &[5; 50]).unwrap();
    assert_eq!(files(), ["4.jpg"]);
    assert_eq!((tiles.get(&key(1)), tiles.used()), (Some(vec![5; 50]), 50));

    // A second server on the folder starts with it empty.
    drop(tiles);
    let tiles = Tiles::open(&dir, 250).unwrap();
    assert_eq!((files(), tiles.get(&key(1))), (Vec::<String>::new(), None));
    drop(tiles);

    // A folder that can't be emptied is an error, not an earlier server's tiles left beside
    // the new.
    use std::os::unix::fs::PermissionsExt;
    let locked = dir.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::write(locked.join("0.jpg"), b"an earlier server's").unwrap();
    let mode = |m: u32| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(m));
    mode(0o500).unwrap();
    let opened = Tiles::open(&dir, 250);
    mode(0o700).unwrap();
    let why = opened.unwrap_err().to_string();
    assert!(why.contains("zoom"), "{why}");
}

#[test]
fn the_limits_are_256_mib_of_memory_and_2_gib_of_disk_for_each_by_default() {
    let limits = ZoomLimits {
        memory: 268_435_456,
        disk: 2_147_483_648,
        frames: 2_147_483_648,
    };
    assert_eq!(ZoomLimits::default(), limits);
}
