//! The bands a frame is written in, and a pyramid's name by default. The workflow itself runs
//! in `tetera-ext`'s tests, loaded from its library, against a store.

use super::{CHUNK, band_rows, bands, named};
use tetera_ext_sdk::artifact::MAX_REGION_BYTES;

#[test]
fn a_frame_is_written_in_bands_of_whole_chunks_each_within_a_region() {
    // 5,472 pixels of colour: 3,584 rows, seven chunks, then the 64 left.
    let row = 5_472 * 3;
    assert_eq!(band_rows(row, None), Ok(3_584));
    assert!(3_584 * row <= MAX_REGION_BYTES && 4_096 * row > MAX_REGION_BYTES);
    assert_eq!(
        bands(3_648, 3_584).collect::<Vec<_>>(),
        [0..3_584, 3_584..3_648]
    );
    // A short picture is one band.
    assert!(bands(100, 3_584).eq(std::iter::once(0..100)));
    // Rows so long that a region holds fewer than a chunk of them: as many as it holds.
    let wide = (1 << 20) * 3 * 4;
    let few = (MAX_REGION_BYTES / wide) as u32;
    assert!(few < CHUNK);
    assert_eq!(band_rows(wide, None), Ok(few));
    assert_eq!(
        bands(12, few).collect::<Vec<_>>(),
        [0..few, few..2 * few, 2 * few..12]
    );
    // As many as asked, up to what a region holds.
    assert_eq!(band_rows(row, Some(7)), Ok(7));
    assert_eq!(band_rows(row, Some(4_088)), Ok(4_088));
    assert_eq!(
        band_rows(row, Some(4_089)),
        Err("bands of 4089 rows of 16416 bytes: a region holds 4088".into())
    );
    // Every row is in one band.
    for (height, rows) in [(1, 1), (511, 512), (513, 512), (4_097, 7)] {
        let all: Vec<_> = bands(height, rows).collect();
        assert_eq!(all.first().unwrap().start, 0);
        assert_eq!(all.last().unwrap().end, height);
        assert!(all.windows(2).all(|w| w[0].end == w[1].start));
        assert!(all.iter().all(|b| b.len() as u32 <= rows));
    }
}

#[test]
fn a_pyramid_is_named_for_its_dataset_and_frame_within_64_characters() {
    assert_eq!(named("a snake", 3), "a snake, frame 3");
    let long = "x".repeat(80);
    let name = named(&long, 12);
    assert_eq!(name.chars().count(), 64);
    assert!(name.ends_with("x, frame 12"), "{name}");
    // Characters, not bytes.
    assert_eq!(named(&"é".repeat(70), 0).chars().count(), 64);
}
