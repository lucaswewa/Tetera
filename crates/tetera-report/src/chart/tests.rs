//! Charts: a histogram's bins and a series' runs, their axes' round numbers, and their text
//! escaped.

use super::*;
use crate::page::outside;

/// Each `<tag …>`'s attribute `name`, in order.
fn each(svg: &str, tag: &str, name: &str) -> Vec<f64> {
    svg.match_indices(&format!("<{tag} "))
        .map(|(at, _)| {
            let rest = &svg[at..];
            let rest = &rest[..rest.find('>').unwrap()];
            let from = rest.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
            rest[from..from + rest[from..].find('"').unwrap()]
                .parse()
                .unwrap()
        })
        .collect()
}

/// The text of each `<text class="{class}" …>`.
fn texts(svg: &str, class: &str) -> Vec<String> {
    svg.match_indices(&format!("<text class=\"{class}\""))
        .map(|(at, _)| {
            let rest = &svg[at..];
            let rest = &rest[rest.find('>').unwrap() + 1..];
            rest[..rest.find("</text>").unwrap()].to_owned()
        })
        .collect()
}

#[test]
fn sturges_rule_gives_the_bins_and_a_hundred_at_most() {
    for (n, bins) in [
        (0, 1),
        (1, 1),
        (2, 2),
        (8, 4),
        (9, 5),
        (1000, 11),
        (1 << 60, 61),
    ] {
        assert_eq!(sturges(n), bins.min(MOST_BINS), "{n}");
    }
}

#[test]
fn bins_run_from_the_least_to_the_most_the_last_holding_the_most() {
    let made = bins(&[0.0, 1.0, 1.0, 2.5, 4.0, f64::NAN, f64::INFINITY], Some(4)).unwrap();
    assert_eq!(
        made,
        Bins {
            from: 0.0,
            width: 1.0,
            counts: vec![1, 2, 1, 1]
        }
    );
    // From the least, not from 0.
    assert_eq!(
        bins(&[30.0, 10.0, 20.0, 12.0], Some(2)),
        Some(Bins {
            from: 10.0,
            width: 10.0,
            counts: vec![2, 2]
        })
    );
    // Sturges' number unless given, at least 1 and at most a hundred.
    assert_eq!(bins(&[1.0, 2.0, 3.0, 4.0], None).unwrap().counts.len(), 3);
    assert_eq!(bins(&[1.0, 2.0], Some(0)).unwrap().counts, vec![2]);
    let many: Vec<f64> = (0..1000).map(f64::from).collect();
    assert_eq!(bins(&many, Some(500)).unwrap().counts.len(), MOST_BINS);
    // Values all the same: a bin 1 wide about them.
    assert_eq!(
        bins(&[7.0, 7.0], Some(5)),
        Some(Bins {
            from: 6.5,
            width: 1.0,
            counts: vec![2]
        })
    );
    // None to bin.
    assert_eq!(bins(&[f64::NAN], None), None);
    assert_eq!(bins(&[], Some(3)), None);
}

#[test]
fn a_histogram_is_a_bar_a_bin_its_height_its_count_on_round_numbers() {
    let values = [0.0, 1.0, 1.0, 2.5, 4.0, 4.0, 4.0];
    let svg = histogram("Areas <of nuclei>", "area (µm²)", &values, Some(4));
    assert!(svg.starts_with(
        "<svg class=\"chart\" viewBox=\"0 0 640 300\" width=\"640\" height=\"300\" role=\"img\" \
         aria-label=\"Areas &lt;of nuclei&gt;\">"
    ));
    // Four bars, a gap of 2 between, across the plot from 64 to 624: 140 a bin.
    assert_eq!(each(&svg, "rect", "x"), vec![65.0, 205.0, 345.0, 485.0]);
    assert_eq!(each(&svg, "rect", "width"), vec![138.0; 4]);
    // Counts 1, 2, 1 and 3 on 0 to 3: the plot 232 high.
    let heights = each(&svg, "rect", "height");
    let third = 232.0 / 3.0;
    for (h, count) in heights.iter().zip([1.0, 2.0, 1.0, 3.0]) {
        assert!((h - count * third).abs() < 0.01, "{heights:?}");
    }
    for (y, h) in each(&svg, "rect", "y").iter().zip(&heights) {
        assert!((y + h - 248.0).abs() < 0.01);
    }
    // Counts by whole numbers; the values' round numbers.
    assert_eq!(texts(&svg, "y"), ["0", "1", "2", "3"]);
    assert_eq!(texts(&svg, "x"), ["0", "1", "2", "3", "4"]);
    assert_eq!(texts(&svg, "name x"), ["area (µm²)"]);
    assert_eq!(texts(&svg, "name y"), ["count"]);
    assert!(svg.ends_with("</svg>"));
    assert_eq!(outside(&svg), Vec::<String>::new());
}

#[test]
fn a_histograms_counts_rise_to_a_round_number_its_bars_a_gap_apart() {
    // The most, 7, under a round 8.
    let values: Vec<f64> = [0.0; 7].into_iter().chain([1.0]).collect();
    let svg = histogram("t", "v", &values, Some(2));
    assert_eq!(texts(&svg, "y"), ["0", "2", "4", "6", "8"]);
    let heights = each(&svg, "rect", "height");
    assert!((heights[0] - 232.0 * 7.0 / 8.0).abs() < 0.01, "{heights:?}");
    // A count of one: 0 and 1, no fractions.
    assert_eq!(texts(&histogram("t", "v", &[3.0], None), "y"), ["0", "1"]);
    // A hundred bins across 560 pixels: each bar 3.6 less its gap.
    let many: Vec<f64> = (0..1000).map(f64::from).collect();
    let widths = each(&histogram("t", "v", &many, Some(100)), "rect", "width");
    assert_eq!(widths.len(), 100);
    assert!(widths.iter().all(|&w| (w - 3.6).abs() < 0.01), "{widths:?}");
}

#[test]
fn a_series_is_a_line_through_each_run_a_dot_alone_between_gaps() {
    let values = [
        Some(1.0),
        Some(3.0),
        None,
        Some(2.0),
        None,
        Some(5.0),
        Some(4.0),
        Some(f64::NAN),
    ];
    let svg = series("Focus", "score", &values);
    // Rows 1 to 8 across 64 to 624: 80 a row. Values 1 to 5 on 1 to 5, 248 to 16: 58 a unit.
    assert!(
        svg.contains("<polyline class=\"line\" points=\"64,248 144,132\"/>"),
        "{svg}"
    );
    assert!(
        svg.contains("<circle class=\"dot\" cx=\"304\" cy=\"190\" r=\"3\"/>"),
        "{svg}"
    );
    assert!(
        svg.contains("<polyline class=\"line\" points=\"464,16 544,74\"/>"),
        "{svg}"
    );
    assert_eq!(svg.matches("<polyline").count(), 2);
    assert_eq!(svg.matches("<circle").count(), 1);
    assert_eq!(texts(&svg, "y"), ["1", "2", "3", "4", "5"]);
    // Eight rows, six steps at most: by twos.
    assert_eq!(texts(&svg, "x"), ["2", "4", "6", "8"]);
    assert_eq!(texts(&svg, "name x"), ["row"]);
    assert_eq!(texts(&svg, "name y"), ["score"]);
    assert_eq!(outside(&svg), Vec::<String>::new());
}

#[test]
fn a_series_axis_rounds_out_its_values_and_counts_rows_by_whole_numbers() {
    // From 0.13 to 0.91: 0 to 1 by fifths.
    let svg = series("t", "v", &[Some(0.13), Some(0.91), Some(0.5)]);
    assert_eq!(texts(&svg, "y"), ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]);
    assert_eq!(texts(&svg, "x"), ["1", "2", "3"]);
    // One value: a span about it, and two rows' room.
    let svg = series("t", "v", &[Some(-3.0)]);
    assert_eq!(texts(&svg, "y"), ["-4.0", "-3.5", "-3.0", "-2.5", "-2.0"]);
    assert_eq!(texts(&svg, "x"), ["1", "2"]);
    assert!(
        svg.contains("<circle class=\"dot\" cx=\"64\" cy=\"132\" r=\"3\"/>"),
        "{svg}"
    );
    // Many rows: round steps of them.
    let many: Vec<Option<f64>> = (0..1000).map(|k| Some(f64::from(k))).collect();
    assert_eq!(
        texts(&series("t", "v", &many), "x"),
        ["200", "400", "600", "800", "1000"]
    );
}

#[test]
fn a_chart_of_nothing_says_so() {
    for svg in [
        histogram("Areas", "a", &[f64::NAN], None),
        series("Areas", "a", &[None, Some(f64::INFINITY)]),
        series("Areas", "a", &[]),
    ] {
        assert!(svg.contains("aria-label=\"Areas\""), "{svg}");
        assert_eq!(texts(&svg, "none"), ["No values to chart."]);
        assert!(!svg.contains("<rect") && !svg.contains("<polyline"));
    }
}

#[test]
fn numbers_in_attributes_are_short() {
    assert_eq!(n(1.0), "1");
    assert_eq!(n(1.5), "1.5");
    assert_eq!(n(2.345), "2.35");
    assert_eq!(n(-0.001), "0");
    assert_eq!(n(-2.0), "-2");
    assert_eq!(n(10.0), "10");
    assert_eq!(scale(5.0, [0.0, 10.0], [100.0, 200.0]), 150.0);
    assert_eq!(scale(5.0, [0.0, 10.0], [200.0, 100.0]), 150.0);
    assert_eq!(scale(2.0, [0.0, 10.0], [200.0, 100.0]), 180.0);
}
