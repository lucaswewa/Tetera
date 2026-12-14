//! Round numbers: their steps, their range, and how they are written.

use super::*;

#[test]
fn steps_are_one_two_or_five_of_a_power_of_ten() {
    for (rough, made) in [
        (0.9, 1.0),
        (1.0, 1.0),
        (1.1, 2.0),
        (2.0, 2.0),
        (2.5, 5.0),
        (5.0, 5.0),
        (6.0, 10.0),
        (0.03, 0.05),
        (230.0, 500.0),
        (0.1, 0.1),
    ] {
        assert_eq!(step(rough), made, "{rough}");
    }
}

#[test]
fn round_numbers_lie_within_the_span_at_most_so_many_apart() {
    let t = ticks(0.0, 10.0, 5);
    assert_eq!(
        (t.values.clone(), t.step),
        (vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0], 2.0)
    );
    let t = ticks(0.13, 0.91, 4);
    assert_eq!(t.values, vec![0.2, 0.4, 0.6, 0.8]);
    assert_eq!(t.step, 0.2);
    // Tenths' multiples as written, not 0.30000000000000004.
    assert_eq!(
        ticks(0.0, 0.5, 5).values,
        vec![0.0, 0.1, 0.2, 0.3, 0.4, 0.5]
    );
    // Below 0, and across it.
    assert_eq!(ticks(-12.0, -1.0, 3).values, vec![-10.0, -5.0]);
    assert_eq!(ticks(-1.0, 1.0, 2).values, vec![-1.0, 0.0, 1.0]);
    // Small, as written: not rounded away.
    assert_eq!(
        ticks(0.0, 5e-7, 5).values,
        vec![0.0, 1e-7, 2e-7, 3e-7, 4e-7, 5e-7]
    );
    // Near a thousand.
    assert_eq!(
        ticks(998.0, 1004.0, 3).values,
        vec![998.0, 1000.0, 1002.0, 1004.0]
    );
    // No span, or a span that isn't one.
    for (from, to) in [(3.0, 3.0), (5.0, 1.0), (0.0, f64::INFINITY)] {
        assert_eq!(
            ticks(from, to, 5),
            Ticks {
                values: vec![from],
                step: 0.0
            }
        );
    }
    // Steps of none are taken as one.
    assert_eq!(ticks(0.0, 4.0, 0).values, vec![0.0]);
}

#[test]
fn a_number_is_written_to_its_steps_places() {
    assert_eq!(label(1000.0, 500.0), "1000");
    assert_eq!(label(0.2, 0.2), "0.2");
    assert_eq!(label(0.25, 0.05), "0.25");
    assert_eq!(label(1.5, 0.5), "1.5");
    assert_eq!(label(2.0, 0.5), "2.0");
    assert_eq!(label(-0.0001, 0.1), "0.0");
    assert_eq!(label(-0.4, 0.1), "-0.4");
    assert_eq!(label(7.0, 0.0), "7");
    assert_eq!(label(0.007, 0.001), "0.007");
}
