//! Pictures held in the page, and shapes drawn over them.

use super::*;
use crate::page::{Page, outside};

fn marked(mark: Mark, label: &str) -> Marked {
    Marked {
        mark,
        label: label.to_owned(),
    }
}

#[test]
fn each_shape_is_drawn_in_its_frames_pixels_a_halo_under_its_colour() {
    let marks = [
        marked(Mark::Point([10.0, 20.5]), "a <dot>"),
        marked(Mark::Line(vec![[0.0, 0.0], [30.25, 40.0], [50.0, 0.0]]), ""),
        marked(
            Mark::Polygon(vec![[1.0, 1.0], [9.0, 1.0], [5.0, 8.0]]),
            "tri",
        ),
        marked(Mark::Box([100.0, 50.0], [20.0, 10.5]), "box"),
    ];
    let svg = overlay([300, 150], &marks);
    // Its viewBox the frame's, stretched with the picture.
    assert!(svg.starts_with(
        "<svg class=\"marks\" viewBox=\"0 0 300 150\" preserveAspectRatio=\"none\" aria-hidden=\"true\">"
    ));
    let shapes = "<circle cx=\"10\" cy=\"20.5\" r=\"2\"/>\n\
                  <polyline points=\"0,0 30.25,40 50,0\"/>\n\
                  <polygon points=\"1,1 9,1 5,8\"/>\n\
                  <rect x=\"100\" y=\"50\" width=\"20\" height=\"10.5\"/>\n";
    assert!(
        svg.contains(&format!(
            "<g class=\"halo\">\n{shapes}</g>\n<g class=\"mark\">\n{shapes}</g>"
        )),
        "{svg}"
    );
    // Labels by a shape's first point, escaped; none for a shape without one. Text a fiftieth of
    // the frame's longer side, a dot a hundred and fiftieth.
    assert!(
        svg.contains(
            "<g class=\"labels\" font-size=\"6\">\n\
         <text x=\"13\" y=\"17.5\">a &lt;dot&gt;</text>\n\
         <text x=\"4\" y=\"-2\">tri</text>\n\
         <text x=\"103\" y=\"47\">box</text>\n</g>"
        ),
        "{svg}"
    );
    assert!(svg.ends_with("</svg>"));
    assert_eq!(outside(&svg), Vec::<String>::new());
}

#[test]
fn labels_are_left_out_over_more_than_a_hundred_shapes() {
    let many = |n: usize| -> Vec<Marked> {
        (0..n)
            .map(|k| marked(Mark::Point([k as f64, 1.0]), &k.to_string()))
            .collect()
    };
    let svg = overlay([1500, 1000], &many(MOST_LABELS));
    assert_eq!(svg.matches("<text").count(), MOST_LABELS);
    assert_eq!(svg.matches("<circle").count(), 2 * MOST_LABELS);
    let svg = overlay([1500, 1000], &many(MOST_LABELS + 1));
    assert_eq!(svg.matches("<text").count(), 0);
    assert_eq!(svg.matches("<circle").count(), 2 * (MOST_LABELS + 1));
    // A frame of no size is drawn as one pixel's.
    assert!(overlay([0, 0], &many(1)).contains("r=\"0.01\""));
}

#[test]
fn a_picture_holds_its_jpeg_in_its_address() {
    let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 16];
    assert_eq!(
        picture(&jpeg, [64, 48], "Frame 1 & \"its\" look"),
        "<img src=\"data:image/jpeg;base64,/9j/4AAQ\" width=\"64\" height=\"48\" \
         alt=\"Frame 1 &amp; &quot;its&quot; look\">"
    );
}

#[test]
fn a_figure_is_its_picture_its_shapes_over_it_and_its_caption() {
    let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 16];
    let mut page = Page::new("t");
    page.figure("Plain <one>", &jpeg, [64, 48], None);
    let marks = [marked(Mark::Point([1.0, 2.0]), "")];
    page.figure("Over", &jpeg, [32, 24], Some(([640, 480], &marks)));
    let html = page.finish();
    assert!(html.contains(
        "<figure>\n<div class=\"picture\"><img src=\"data:image/jpeg;base64,/9j/4AAQ\" width=\"64\" \
         height=\"48\" alt=\"Plain &lt;one&gt;\"></div>\n\
         <figcaption>Plain &lt;one&gt;</figcaption>\n</figure>\n"
    ), "{html}");
    assert!(
        html.contains(&format!(
            "<div class=\"picture\"><img src=\"data:image/jpeg;base64,/9j/4AAQ\" width=\"32\" \
         height=\"24\" alt=\"Over\">{}</div>\n<figcaption>Over</figcaption>",
            overlay([640, 480], &marks)
        )),
        "{html}"
    );
    assert_eq!(outside(&html), Vec::<String>::new());
}

#[test]
fn a_chart_is_its_svg_and_its_caption() {
    let mut page = Page::new("t");
    page.chart("Areas & more", "<svg class=\"chart\"></svg>");
    assert!(page.finish().contains(
        "<figure>\n<svg class=\"chart\"></svg>\n<figcaption>Areas &amp; more</figcaption>\n</figure>\n"
    ));
}

#[test]
fn a_picture_is_fitted_by_the_mean_of_squares_of_its_pixels() {
    // As it is, if it fits.
    let grey: Vec<u8> = (0..12).collect();
    assert_eq!(fitted(&grey, [4, 3], 1, 4), (grey.clone(), [4, 3]));
    // Halved: squares of 2, the right column and bottom row of fewer, rounded to the nearest.
    //  0  1  2  3
    //  4  5  6  7
    //  8  9 10 11
    assert_eq!(fitted(&grey, [4, 3], 1, 3), (vec![3, 5, 9, 11], [2, 2]));
    // Thirds: 5 × 4 into 2 × 2, the least k that fits 2.
    let bigger: Vec<u8> = (0..20).map(|v| v * 10).collect();
    let (made, size) = fitted(&bigger, [5, 4], 1, 2);
    assert_eq!(size, [2, 2]);
    // [0,1,2 × rows 0-2] mean of 0,10,20,50,60,70,100,110,120 = 60; [3,4 × 0-2]: 30,40,80,90,130,140 → 85;
    // [0-2 × row 3]: 150,160,170 → 160; [3,4 × 3]: 180,190 → 185.
    assert_eq!(made, vec![60, 85, 160, 185]);
    // Channels apart, interleaved.
    let rgb = [10, 100, 200, 20, 110, 210, 30, 120, 220, 40, 130, 230];
    assert_eq!(fitted(&rgb, [2, 2], 3, 1), (vec![25, 115, 215], [1, 1]));
    // 255s don't overflow; a half rounds up.
    assert_eq!(fitted(&[255, 255, 255, 254], [2, 2], 1, 1).0, vec![255]);
    assert_eq!(fitted(&[0, 1], [2, 1], 1, 1).0, vec![1]);
    // A camera's frame within 1,600: by four, 1,368 × 912.
    let side = |w: u32, h: u32| fitted(&vec![0; (w * h) as usize], [w, h], 1, MOST_SIDE).1;
    assert_eq!(side(5472, 3648), [1368, 912]);
    assert_eq!(side(1600, 1601), [800, 801]);
    assert_eq!(side(1601, 10), [801, 5]);
    // Fitted within nothing, as within one.
    assert_eq!(fitted(&[7, 9], [2, 1], 1, 0), (vec![8], [1, 1]));
}
