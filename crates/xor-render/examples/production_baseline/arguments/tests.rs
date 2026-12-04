use super::*;
#[test]
fn rejects_unbounded_work_and_unknown_backends() {
    for args in [
        vec!["--instances", "1000001"],
        vec!["--material-variants", "4097"],
        vec!["--backend", "software"],
        vec!["--frames", "0"],
        vec!["--case", "unknown"],
        vec!["--deferred-frames", "4"],
        vec!["--visible-percent", "101"],
        vec!["--update-percent", "101"],
        vec!["--local-lights", "4097"],
        vec!["--light-layout", "unknown"],
        vec!["--light-depth"],
        vec!["--light-directory"],
    ] {
        assert!(parse(args.into_iter().map(str::to_string)).is_err());
    }
    assert!(
        parse(["--dry-run"].into_iter().map(str::to_string))
            .unwrap()
            .dry_run
    );
}

#[test]
fn lighting_pairs_accept_bounded_count_and_only_change_depth_flag() {
    let parsed = parse(
        [
            "--local-lights",
            "1024",
            "--light-layout",
            "full",
            "--light-depth",
            "--size",
            "1024",
        ]
        .into_iter()
        .map(str::to_string),
    )
    .unwrap();
    assert_eq!(parsed.local_lights, 1024);
    assert!(parsed.light_depth && matches!(parsed.light_layout, LightLayout::Full));
    assert!(!parsed.light_directory);
    assert_eq!(parsed.size, 1024);
    assert!(parse(
        ["--local-lights", "4", "--light-depth"]
            .into_iter()
            .map(str::to_string)
    )
    .is_err());
}

#[test]
fn default_preview_preserves_existing_arguments_without_source_io() {
    let parsed = parse(std::iter::empty()).unwrap();
    assert!(parsed.environment == EnvironmentChoice::Preview);
    assert!(parsed.environment_source.is_none());
    assert!(!parsed.light_directory);
    assert_eq!(parsed.warmup, 4);
}

#[test]
fn hdr_requires_source_extension_and_actual_completion_warmup() {
    for args in [
        vec!["--environment", "hdr"],
        vec!["--environment", "hdr", "--environment-source", "input.exr"],
        vec![
            "--environment",
            "preview",
            "--environment-source",
            "input.hdr",
        ],
        vec![
            "--environment",
            "disabled",
            "--environment-source",
            "input.hdr",
        ],
        vec![
            "--environment",
            "hdr",
            "--environment-source",
            "input.hdr",
            "--deferred-frames",
            "3",
            "--warmup",
            "3",
        ],
        vec!["--environment", "sky"],
    ] {
        assert!(parse(args.into_iter().map(str::to_string)).is_err());
    }
}

#[test]
fn hdr_dry_run_does_not_read_source_and_accepts_uppercase_extension() {
    let parsed = parse(
        [
            "--environment",
            "hdr",
            "--environment-source",
            "not-present.HDR",
            "--deferred-frames",
            "3",
            "--warmup",
            "4",
            "--dry-run",
        ]
        .into_iter()
        .map(str::to_string),
    )
    .unwrap();
    assert!(parsed.environment == EnvironmentChoice::Hdr && parsed.dry_run);
    assert_eq!(parsed.deferred_frames, 3);
}
