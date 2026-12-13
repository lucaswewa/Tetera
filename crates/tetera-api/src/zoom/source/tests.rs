//! An image artifact as deep zoom, and its labels each in its own colour (P4.08b).

use super::*;
use crate::tests::Scratch;
use crate::zoom::cache::ZoomLimits;
use crate::zoom::dzi_path;
use crate::zoom::tests::{bench_with, keep};
use serde_json::json;
use std::collections::BTreeSet;
use tetera_store::export::png::decode;

#[test]
fn each_label_has_its_colour_and_none_has_nothing() {
    assert_eq!(colour(0), [0; 4]);
    let all: Vec<[u8; 4]> = (1..=300).map(colour).collect();
    assert!(all.iter().all(|c| c[3] == 255));
    // Bright, and never grey.
    assert!(
        all.iter()
            .all(|c| c[..3].contains(&255) && c[..3].contains(&64))
    );
    let distinct: BTreeSet<_> = all.iter().collect();
    assert!(distinct.len() > 250, "{} colours", distinct.len());
    // Labels next to one another, as touching cells have, are far apart.
    for pair in all.windows(2) {
        let off: u32 = (0..3)
            .map(|c| u32::from(pair[0][c].abs_diff(pair[1][c])))
            .sum();
        assert!(off > 190, "{pair:?}");
    }
    assert_eq!(colour(u16::MAX)[3], 255);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_images_labels_are_served_in_colour_and_the_image_as_a_pyramid_is() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench_with(&scratch, ZoomLimits::default()).await;
    // Cells of 8 × 8 pixels, every other one empty, over two blocks: 600 × 40.
    let label = |x: u32, y: u32| {
        let (cx, cy) = (x / 8, y / 8);
        if (cx + cy) % 2 == 0 {
            0
        } else {
            (1 + cy * 75 + cx) as u16
        }
    };
    let pixels: Vec<u16> = (0..600 * 40).map(|i| label(i % 600, i / 600)).collect();
    let image = |channels: u8, sample: &str| json!({ "kind": "image", "width": 600, "height": 40, "channels": channels, "sample": sample });
    let id = keep(&store, &dataset, image(1, "u16"), vec![Pixels::U16(pixels)]);
    let path = |rest: &str| format!("/api/v1/zoom/{id}/{rest}");

    let dzi = client.get(&path("labels.dzi")).await;
    assert_eq!(dzi.status, 200, "{}", dzi.text());
    assert!(dzi.text().contains("Format=\"png\""), "{}", dzi.text());
    assert!(dzi.text().contains("Width=\"600\" Height=\"40\""));
    // The largest level's last tile, past its block's edge; and three levels down, where each
    // cell is a pixel: still its own colour, not its neighbours' mean.
    for (level, tile, every) in [(10, [2, 0], 1), (10, [0, 0], 1), (7, [0, 0], 8)] {
        let answer = client
            .get(&path(&format!(
                "labels_files/{level}/{}_{}.png",
                tile[0], tile[1]
            )))
            .await;
        assert_eq!(answer.status, 200, "{}", answer.text());
        assert_eq!(answer.header("content-type"), Some("image/png"));
        let got = decode(&answer.body).unwrap();
        let wide = 600u32.div_ceil(every);
        assert_eq!(got.width, 256.min(wide - 256 * tile[0]));
        assert_eq!((got.height, got.channels), (40 / every, 4));
        let expected: Vec<u8> = (0..got.width * got.height)
            .flat_map(|i| {
                let (x, y) = (256 * tile[0] + i % got.width, i / got.width);
                colour(label(x * every, y * every))
            })
            .collect();
        assert_eq!(got.samples, Samples::U8(expected), "level {level}");
    }
    // The same image without its labels: grey, its lower levels means.
    let answer = client.get(&dzi_path(&id)).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let small = client.get(&path("image_files/0/0_0.jpg?white=375")).await;
    assert_eq!(small.status, 200);
    let shown = tetera_imaging::jpeg::decode_rgb(&small.body).unwrap();
    assert!((40..90).contains(&shown.data()[0]), "{:?}", shown.data());

    let refused = |id: &str| {
        format!("artifact {id} isn't a picture of labels: those are whole numbers, one to a pixel")
    };
    let colour = keep(
        &store,
        &dataset,
        image(3, "u8"),
        vec![Pixels::U8(vec![9; 72_000])],
    );
    let floats = keep(
        &store,
        &dataset,
        image(1, "f32"),
        vec![Pixels::F32(vec![0.5; 24_000])],
    );
    for id in [colour, floats] {
        let answer = client.get(&format!("/api/v1/zoom/{id}/labels.dzi")).await;
        assert_eq!((answer.status.as_u16(), answer.text()), (404, refused(&id)));
        assert_eq!(client.get(&dzi_path(&id)).await.status, 200);
    }
    let past = client.get(&path("labels_files/10/3_0.png")).await;
    assert_eq!(past.status, 404);
    client.stop().await;
}
