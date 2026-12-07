//! Tests for the Keep a Changelog rules that are checked after the document structure is parsed.

#![allow(clippy::unwrap_used)]
#![allow(unused_crate_dependencies)]
#![allow(missing_docs)]

use keep_a_changelog_file::{Changelog, ReleaseDate, ReleaseVersion};

const PREAMBLE: &str = "# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]
";

fn diagnostics(releases: &str) -> Vec<(usize, String)> {
    format!("{PREAMBLE}\n{releases}")
        .parse::<Changelog>()
        .unwrap_err()
        .into_iter()
        .map(|diagnostic| (diagnostic.position.start.line, diagnostic.message))
        .collect()
}

fn is_valid(releases: &str) -> bool {
    format!("{PREAMBLE}\n{releases}")
        .parse::<Changelog>()
        .is_ok()
}

#[test]
fn releases_must_be_ordered_by_version() {
    assert_eq!(
        diagnostics(
            "## [1.0.0] - 2024-01-01\n\n### Added\n\n- One\n\n## [1.1.0] - 2024-01-01\n\n### Added\n\n- Two\n"
        ),
        vec![(
            16,
            "Release 1.1.0 must be listed before release 1.0.0 (releases must be ordered from newest to oldest version)".to_string()
        )]
    );
}

#[test]
fn releases_must_be_ordered_by_date() {
    assert_eq!(
        diagnostics(
            "## [1.1.0] - 2024-01-01\n\n### Added\n\n- Two\n\n## [1.0.0] - 2024-02-01\n\n### Added\n\n- One\n"
        ),
        vec![(
            16,
            "Release 1.0.0 (2024-02-01) must not be dated after release 1.1.0 (2024-01-01) which is listed before it (releases must be ordered from newest to oldest date)".to_string()
        )]
    );
}

#[test]
fn releases_on_the_same_date_are_valid() {
    assert!(is_valid(
        "## [1.1.0] - 2024-01-01\n\n### Added\n\n- Two\n\n## [1.0.0] - 2024-01-01\n\n### Added\n\n- One\n"
    ));
}

#[test]
fn a_single_out_of_order_release_is_reported_once() {
    // only 1.5.0 is out of place, the releases after it should be compared to 2.0.0
    let diagnostics = diagnostics(
        "## [2.0.0] - 2024-04-01 [NO CHANGES]\n\n## [1.0.0] - 2024-03-01 [NO CHANGES]\n\n## [1.5.0] - 2024-02-01 [NO CHANGES]\n\n## [0.9.0] - 2024-01-01 [NO CHANGES]\n",
    );
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0]
        .1
        .starts_with("Release 1.5.0 must be listed before release 1.0.0"));
}

#[test]
fn prerelease_versions_are_ordered_before_their_release() {
    assert!(is_valid(
        "## [1.0.0] - 2024-02-01 [NO CHANGES]\n\n## [1.0.0-rc.2] - 2024-01-02 [NO CHANGES]\n\n## [1.0.0-rc.1] - 2024-01-01 [NO CHANGES]\n"
    ));
    assert!(!is_valid(
        "## [1.0.0-rc.1] - 2024-01-01 [NO CHANGES]\n\n## [1.0.0] - 2024-01-01 [NO CHANGES]\n"
    ));
}

#[test]
fn release_dates_must_be_zero_padded_iso_dates() {
    assert!("2024-01-05".parse::<ReleaseDate>().is_ok());
    for invalid in [
        "2024-1-5",
        "2024-01-5",
        "24-01-05",
        "2024/01/05",
        "2024-13-01",
        "2024-02-30",
        "Jan 5, 2024",
    ] {
        assert!(
            invalid.parse::<ReleaseDate>().is_err(),
            "{invalid} should be invalid"
        );
    }
    assert_eq!(
        diagnostics("## [1.0.0] - 2024-1-5\n\n### Added\n\n- One\n").len(),
        1
    );
}

#[test]
fn release_versions_must_be_semver() {
    for valid in ["1.0.0", "1.0.0-rc.1", "1.0.0+build.5", "10.20.30"] {
        assert!(valid.parse::<ReleaseVersion>().is_ok(), "{valid}");
    }
    for invalid in ["1.0", "v1.0.0", "1.0.0.0", "a.b.c", "01.0.0"] {
        assert!(invalid.parse::<ReleaseVersion>().is_err(), "{invalid}");
    }
}

#[test]
fn listing_no_changes_suggests_the_no_changes_tag() {
    for list in ["- No changes.", "* No changes", "- no changes"] {
        let diagnostics = diagnostics(&format!("## [1.0.0] - 2024-01-01\n\n{list}\n"));
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            diagnostics[0]
                .1
                .starts_with("Releases without changes must be tagged with `[NO CHANGES]`"),
            "{diagnostics:?}"
        );
    }
}

#[test]
fn changes_without_a_change_group_are_reported_once() {
    let diagnostics = diagnostics("## [1.0.0] - 2024-01-01\n\n- Some change\n");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0]
        .1
        .starts_with("Changes must be listed under a change group heading"));
}

#[test]
fn release_with_nothing_in_it_is_reported() {
    let diagnostics = diagnostics("## [1.0.0] - 2024-01-01\n");
    assert_eq!(
        diagnostics,
        vec![(
            10,
            "Release 1.0.0 has no changes. List its changes under a change group (e.g., `### Added`) or tag it with `[NO CHANGES]`: `## [1.0.0] - 2024-01-01 [NO CHANGES]`"
                .to_string()
        )]
    );
}

#[test]
fn misspelled_change_group_is_reported_once() {
    assert_eq!(
        diagnostics("## [1.0.0] - 2024-01-01\n\n### Addedd\n\n- One\n"),
        vec![(
            12,
            "Unknown change group `### Addedd`, expected one of `### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed`, or `### Security`".to_string()
        )]
    );
}
