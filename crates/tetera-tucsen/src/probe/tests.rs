use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|a| a.to_string()).collect()
}

#[test]
fn the_probes_options_are_read_with_their_values() {
    let options = Options::parse(&args(&[
        "--mode",
        "1",
        "--bits",
        "16",
        "--rgb",
        "--seconds",
        "2.5",
        "--exposure",
        "3",
        "--frames",
        "40",
        "--table",
        "--record",
        "s.jsonl",
    ]))
    .unwrap();
    let s = options.settings;
    assert_eq!((s.mode, s.bits, s.format), (1, 16, Format::Rgb888));
    assert_eq!(
        (s.duration, s.exposure_ms),
        (Duration::from_millis(2_500), 3.0)
    );
    assert_eq!(s.frames, Some(40));
    assert!(options.table && !options.field && !options.smoke);
    assert_eq!(options.record, Some(PathBuf::from("s.jsonl")));
    let none = Options::parse(&[]).unwrap();
    assert_eq!(none, Options::default());
    assert_eq!(none.settings.frames, None, "by time, unless said");
    let replay = Options::parse(&args(&["--smoke", "--replay", "p.jsonl", "--field"])).unwrap();
    assert!(replay.smoke && replay.field);
    assert_eq!(replay.replay, Some(PathBuf::from("p.jsonl")));
}

#[test]
fn a_wrong_option_is_refused_saying_why() {
    for (list, said) in [
        (&["--mode"][..], "`--mode` wants a value after it"),
        (&["--bits", "x"], "`--bits` wants a number, not `x`"),
        (&["--fast"], "the probe has no option `--fast`"),
        (&["--record", "a", "--replay", "b"], "together"),
        (&["--record", "a"], "`--record` wants `--frames N`"),
    ] {
        let e = Options::parse(&args(list)).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument);
        assert!(e.message().contains(said), "{list:?}: {e}");
    }
    assert!(
        Options::parse(&args(&["--record", "a", "--field"])).is_ok(),
        "the field counts its own frames"
    );
}

#[test]
fn a_session_keeps_the_options_but_where_it_was_written() {
    let kept = Options::recorded(&args(&[
        "--mode", "1", "--record", "s.jsonl", "--frames", "9",
    ]));
    assert_eq!(kept, ["--mode", "1", "--frames", "9"]);
}
