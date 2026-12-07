//! Tests that valid changelogs are never modified when they are parsed and written back out, that
//! modifications only touch the parts of the document that changed, and that the parser never
//! panics on malformed input.

#![allow(clippy::unwrap_used)]
#![allow(unused_crate_dependencies)]
#![allow(missing_docs)]

use keep_a_changelog_file::{ChangeGroup, Changelog, PromoteOptions};

const FIXTURES: &[(&str, &str)] = &[
    (
        "keep-a-changelog.md",
        include_str!("fixtures/keep-a-changelog.md"),
    ),
    (
        "real-world-patterns.md",
        include_str!("fixtures/real-world-patterns.md"),
    ),
];

const PREAMBLE: &str = "# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
";

fn parse(input: &str) -> Changelog {
    match input.parse::<Changelog>() {
        Ok(changelog) => changelog,
        Err(diagnostics) => panic!(
            "Expected changelog to be valid but got:\n{}\n\n{input}",
            diagnostics
                .iter()
                .map(|d| format!("{}: {}", d.position.start.line, d.message))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    }
}

/// Asserts that the input is written back out unchanged, and that a modified copy of it can be
/// written and parsed back into the same changelog.
fn assert_round_trip(input: &str) -> Changelog {
    let changelog = parse(input);
    assert_eq!(changelog.to_string(), input);
    assert_modifications_round_trip(&changelog);
    changelog
}

/// Adds an item to every change group, promotes the unreleased changes, and checks that the
/// written output parses back into an identical changelog.
fn assert_modifications_round_trip(changelog: &Changelog) {
    let mut modified = changelog.clone();
    for change_group in [
        ChangeGroup::Added,
        ChangeGroup::Changed,
        ChangeGroup::Deprecated,
        ChangeGroup::Removed,
        ChangeGroup::Fixed,
        ChangeGroup::Security,
    ] {
        modified
            .unreleased
            .add(change_group, format!("New {change_group} item"));
    }
    let reparsed = parse(&modified.to_string());
    assert_eq!(reparsed, modified, "{modified}");

    modified
        .promote_unreleased(
            &PromoteOptions::new("999.0.0".parse().unwrap())
                .with_date("2999-01-01".parse().unwrap())
                .with_link("https://example.com/v999.0.0".parse().unwrap()),
        )
        .unwrap();
    let reparsed = parse(&modified.to_string());
    assert_eq!(reparsed, modified, "{modified}");
}

#[test]
fn fixtures_round_trip() {
    for (name, contents) in FIXTURES {
        println!("{name}");
        assert_round_trip(contents);
    }
}

#[test]
fn round_trip_asterisk_bullets() {
    let changelog = assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n* First\n* Second\n"
    ));
    assert_eq!(
        changelog.unreleased.changes.iter().next().unwrap().1,
        &vec!["First".to_string(), "Second".to_string()]
    );
}

#[test]
fn round_trip_plus_bullets() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n+ First\n+ Second\n"
    ));
}

#[test]
fn round_trip_indented_bullets() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n  - First\n  - Second\n"
    ));
}

#[test]
fn round_trip_unbracketed_headers() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## Unreleased\n\n## 1.0.0 - 2024-01-01\n\n### Added\n\n- First\n"
    ));
}

#[test]
fn round_trip_extra_blank_lines() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n\n\n## [Unreleased]\n\n\n\n### Added\n\n\n- First\n\n\n\n## [1.0.0] - 2024-01-01\n\n### Fixed\n\n- Second\n\n\n\n[unreleased]: https://example.com/compare/v1.0.0...HEAD\n\n[1.0.0]: https://example.com/v1.0.0\n\n\n"
    ));
}

#[test]
fn round_trip_crlf() {
    let input = format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- First\n- Second\n\n## [1.0.0] - 2024-01-01\n\n### Fixed\n\n- Third\n\n[unreleased]: https://example.com/compare/v1.0.0...HEAD\n[1.0.0]: https://example.com/v1.0.0\n"
    )
    .replace('\n', "\r\n");
    let changelog = assert_round_trip(&input);
    assert_eq!(
        changelog.unreleased.changes.iter().next().unwrap().1,
        &vec!["First".to_string(), "Second".to_string()]
    );
}

#[test]
fn round_trip_no_trailing_newline() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- First"
    ));
}

#[test]
fn round_trip_links_out_of_order() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n## [1.1.0] - 2024-02-01\n\n### Added\n\n- Second\n\n## [1.0.0] - 2024-01-01\n\n### Added\n\n- First\n\n[1.0.0]: https://example.com/v1.0.0\n[unreleased]: https://example.com/compare/v1.1.0...HEAD\n[1.1.0]: https://example.com/v1.1.0\n"
    ));
}

#[test]
fn round_trip_links_with_original_casing() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n[Unreleased]: https://example.com/compare/v1.0.0...HEAD\n"
    ));
}

#[test]
fn round_trip_loose_list() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- First\n\n- Second\n\n- Third\n"
    ));
}

#[test]
fn round_trip_nested_list() {
    let changelog = assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- Parent\n  - Child one\n  - Child two\n- Sibling\n"
    ));
    assert_eq!(
        changelog.unreleased.changes.iter().next().unwrap().1,
        &vec![
            "Parent\n  - Child one\n  - Child two".to_string(),
            "Sibling".to_string()
        ]
    );
}

#[test]
fn round_trip_multi_paragraph_item() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- First paragraph.\n\n  Second paragraph.\n- Another item\n"
    ));
}

#[test]
fn round_trip_code_block_in_item() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- Added a config option:\n  ```toml\n  [com.example.widget]\n  enabled = true\n  ```\n- Another item\n"
    ));
}

#[test]
fn round_trip_inline_code_wrapped_across_lines() {
    // this used to panic when re-serializing markdown
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- Run (`<topic> <action>\n  <resource>`) now\n"
    ));
}

#[test]
fn round_trip_inline_markdown() {
    let changelog = assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- Some **bold**, _emphasis_, `code`, and a [link](https://example.com). ([#123](https://example.com/pull/123))\n"
    ));
    assert_eq!(
        changelog.unreleased.changes.iter().next().unwrap().1,
        &vec!["Some **bold**, _emphasis_, `code`, and a [link](https://example.com). ([#123](https://example.com/pull/123))".to_string()]
    );
}

#[test]
fn round_trip_unicode() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- Norsk bokmål, 日本語, and emoji 🎉 support\n- Ünïcödé\n"
    ));
}

#[test]
fn round_trip_prerelease_versions() {
    let changelog = assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n## [1.0.0] - 2024-02-01\n\n### Added\n\n- Final\n\n## [1.0.0-rc.1] - 2024-01-01\n\n### Added\n\n- Candidate\n\n[1.0.0-rc.1]: https://example.com/v1.0.0-rc.1\n"
    ));
    assert!(changelog
        .releases
        .contains_version(&"1.0.0-rc.1".parse().unwrap()));
}

#[test]
fn round_trip_release_tags() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n## [1.1.0] - 2024-02-01 [NO CHANGES]\n\n## [1.0.0] - 2024-01-01 [yanked]\n\n### Added\n\n- First\n"
    ));
}

#[test]
fn round_trip_release_with_no_changes_followed_by_links() {
    assert_round_trip(&format!(
        "{PREAMBLE}\n## [Unreleased]\n\n## [1.0.0] - 2024-01-01 [NO CHANGES]\n\n[unreleased]: https://example.com/compare/v1.0.0...HEAD\n[1.0.0]: https://example.com/v1.0.0\n"
    ));
}

#[test]
fn adding_to_an_existing_group_keeps_the_formatting() {
    let input = format!(
        "{PREAMBLE}\n\n## Unreleased\n\n### Fixed\n\n* First\n* Second\n\n\n## 1.0.0 - 2024-01-01\n\n### Fixed\n\n*   Old\n"
    );
    let mut changelog = parse(&input);
    changelog.unreleased.add(ChangeGroup::Fixed, "Third");
    assert_eq!(
        changelog.to_string(),
        input.replace("* Second\n", "* Second\n* Third\n")
    );
}

#[test]
fn adding_a_new_group_uses_the_documents_list_marker() {
    let input =
        format!("{PREAMBLE}\n## [Unreleased]\n\n## [1.0.0] - 2024-01-01\n\n### Fixed\n\n* Old\n");
    let mut changelog = parse(&input);
    changelog.unreleased.add(ChangeGroup::Added, "New");
    assert_eq!(
        changelog.to_string(),
        input.replace(
            "## [Unreleased]\n",
            "## [Unreleased]\n\n### Added\n\n* New\n"
        )
    );
}

#[test]
fn promoting_only_changes_the_unreleased_section_and_links() {
    let (_, input) = FIXTURES[0];
    let mut changelog = parse(input);
    assert!(!changelog.unreleased.changes.is_empty());
    changelog
        .promote_unreleased(
            &PromoteOptions::new("1.2.0".parse().unwrap())
                .with_date("2024-01-01".parse().unwrap())
                .with_link("https://example.com/v1.2.0".parse().unwrap()),
        )
        .unwrap();

    let unreleased_link =
        "[unreleased]: https://github.com/olivierlacan/keep-a-changelog/compare/v1.1.1...HEAD\n";
    assert!(input.contains(unreleased_link));
    assert_eq!(
        changelog.to_string(),
        input
            .replacen(
                "## [Unreleased]\n\n",
                "## [Unreleased]\n\n## [1.2.0] - 2024-01-01\n\n",
                1
            )
            .replacen(
                unreleased_link,
                &format!("{unreleased_link}\n[1.2.0]: https://example.com/v1.2.0\n"),
                1
            )
    );
}

#[test]
fn promoting_keeps_crlf_line_endings() {
    let input = format!(
        "{PREAMBLE}\n## [Unreleased]\n\n### Added\n\n- First\n\n## [1.0.0] - 2024-01-01\n\n### Fixed\n\n- Old\n\n[unreleased]: https://example.com/compare/v1.0.0...HEAD\n[1.0.0]: https://example.com/v1.0.0\n"
    );
    let mut changelog = parse(&input.replace('\n', "\r\n"));
    changelog
        .promote_unreleased(
            &PromoteOptions::new("1.1.0".parse().unwrap())
                .with_date("2024-02-01".parse().unwrap())
                .with_link("https://example.com/v1.1.0".parse().unwrap()),
        )
        .unwrap();
    let expected = input
        .replace(
            "## [Unreleased]\n\n### Added\n\n- First\n\n",
            "## [Unreleased]\n\n## [1.1.0] - 2024-02-01\n\n### Added\n\n- First\n\n",
        )
        .replace(
            "[1.0.0]: https://example.com/v1.0.0\n",
            "[1.1.0]: https://example.com/v1.1.0\n[1.0.0]: https://example.com/v1.0.0\n",
        )
        .replace('\n', "\r\n");
    assert_eq!(changelog.to_string(), expected);
}

/// Applies simple line-level mutations (delete, duplicate, truncate, swap) to every line of the
/// smaller fixtures. Parsing must never panic, and anything that parses successfully must round
/// trip.
#[test]
fn mutated_fixtures_never_panic_and_valid_results_round_trip() {
    for (name, contents) in FIXTURES
        .iter()
        .filter(|(_, contents)| contents.lines().count() < 300)
    {
        let lines = contents.lines().collect::<Vec<_>>();
        for i in 0..lines.len() {
            let mut mutations = vec![];

            let mut deleted = lines.clone();
            deleted.remove(i);
            mutations.push(deleted);

            let mut duplicated = lines.clone();
            duplicated.insert(i, lines[i]);
            mutations.push(duplicated);

            let mut truncated = lines.clone();
            truncated[i] = &lines[i][..lines[i].floor_char_boundary_compat(lines[i].len() / 2)];
            mutations.push(truncated);

            if i + 1 < lines.len() {
                let mut swapped = lines.clone();
                swapped.swap(i, i + 1);
                mutations.push(swapped);
            }

            for mutation in mutations {
                let input = mutation.join("\n") + "\n";
                let result = std::panic::catch_unwind(|| input.parse::<Changelog>())
                    .unwrap_or_else(|_| {
                        panic!("Parser panicked on mutation of {name} line {i}:\n{input}")
                    });
                match result {
                    Ok(changelog) => {
                        assert_eq!(changelog.to_string(), input, "{name} line {i}");
                        assert_modifications_round_trip(&changelog);
                    }
                    Err(diagnostics) => assert_ne!(diagnostics.len(), 0),
                }
            }
        }
    }
}

trait FloorCharBoundary {
    fn floor_char_boundary_compat(&self, index: usize) -> usize;
}

impl FloorCharBoundary for str {
    fn floor_char_boundary_compat(&self, mut index: usize) -> usize {
        while !self.is_char_boundary(index) {
            index -= 1;
        }
        index
    }
}

#[test]
fn real_world_patterns_are_parsed_into_items() {
    let (_, input) = FIXTURES[1];
    let changelog = parse(input);
    let items = |version: &str, change_group| {
        changelog
            .releases
            .get_version(&version.parse().unwrap())
            .unwrap()
            .changes
            .iter()
            .find(|(group, _)| **group == change_group)
            .unwrap()
            .1
            .clone()
    };

    // change groups keep the order they were written in
    let groups = changelog
        .releases
        .get_version(&"3.2.1".parse().unwrap())
        .unwrap()
        .changes
        .iter()
        .map(|(group, _)| *group)
        .collect::<Vec<_>>();
    assert_eq!(
        groups,
        vec![ChangeGroup::Changed, ChangeGroup::Fixed, ChangeGroup::Added]
    );

    // wrapped lines stay part of their item
    assert_eq!(
        items("2.3.1", ChangeGroup::Fixed)[0],
        "`SprocketNotFound` errors now return a list of suggested sprocket names.\n  ([#290](https://example.com/acme/widget/pull/290))"
    );

    // nested lists (with 2 or 4 space indents) stay part of their parent item
    let changed = items("3.0.0", ChangeGroup::Changed);
    assert_eq!(changed.len(), 3);
    assert!(changed[1].ends_with("/plugins/widget-runner/CHANGELOG.md)"));
    let changed = items("2.4.0", ChangeGroup::Changed);
    assert_eq!(changed.len(), 1);
    assert!(changed[0].ends_with("    - Invalid keys now error, previously they were ignored"));

    // releases don't need a link
    assert!(changelog
        .releases
        .get_version(&"1.0.0".parse().unwrap())
        .unwrap()
        .link
        .is_none());
}
