use crate::gha::{get_boolean_input, get_multiline_input, InputError, Location};
use glob::glob;
use keep_a_changelog_file::{Changelog, Changes, Diagnostic};
use std::fmt::{Display, Formatter};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

mod gha;
mod git;

fn main() {
    match execute_action() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(error) => {
            gha::error(&error.to_string());
            std::process::exit(1);
        }
    }
}

/// Runs the validations and returns whether they all passed.
fn execute_action() -> Result<bool, ActionError> {
    let patterns = get_multiline_input("changelog_files");
    let validate_contents = get_boolean_input("validate_contents")?;
    let validate_unreleased = get_boolean_input("validate_unreleased")?;

    let changelog_files = find_changelog_files(&patterns)?;

    let base_ref = if validate_unreleased {
        let base_ref = gha::base_ref();
        match &base_ref {
            Some(base_ref) => git::fetch(base_ref).map_err(ActionError::Git)?,
            None => gha::notice(
                "Skipping the check for new unreleased entries since this is not a pull request",
            ),
        }
        base_ref
    } else {
        None
    };

    let mut reports = vec![];
    for changelog_file in changelog_files {
        gha::debug(&format!("Processing {}", changelog_file.display()));
        let contents = fs::read_to_string(&changelog_file)
            .map_err(|error| ActionError::ReadChangelog(changelog_file.clone(), error))?;
        let changelog = contents.parse::<Changelog>();

        let contents_validation = match (&changelog, validate_contents) {
            (_, false) => ContentsValidation::Skipped,
            (Ok(_), true) => ContentsValidation::Pass,
            (Err(diagnostics), true) => {
                for diagnostic in diagnostics {
                    annotate(&changelog_file, diagnostic);
                }
                ContentsValidation::Fail(diagnostics.clone())
            }
        };

        let unreleased_validation = match (&changelog, &base_ref) {
            (Ok(changelog), Some(_)) => {
                let base = git::show_fetched(&changelog_file)
                    .map_err(ActionError::Git)?
                    .and_then(|contents| contents.parse::<Changelog>().ok());
                UnreleasedValidation::Checked(count_new_entries(
                    &changelog.unreleased.changes,
                    base.as_ref().map(|base| &base.unreleased.changes),
                ))
            }
            _ => UnreleasedValidation::Skipped,
        };

        reports.push(ValidationReport {
            changelog_file,
            contents_validation,
            unreleased_validation,
        });
    }

    write_step_summary(&reports)?;

    let contents_passed = reports
        .iter()
        .all(|report| !matches!(report.contents_validation, ContentsValidation::Fail(_)));

    // Only one of the changelogs needs new entries (e.g., a pull request in a repository with a
    // changelog per package will usually only touch one of them). The check can't fail if any of
    // the changelogs couldn't be checked since the new entries could be in that one.
    let unreleased_passed = base_ref.is_none()
        || reports
            .iter()
            .any(|report| report.unreleased_validation != UnreleasedValidation::Checked(0));
    if !unreleased_passed {
        gha::error(
            "No new entries were added to the Unreleased section of any changelog. Describe the changes made by this pull request in the Unreleased section.",
        );
    }

    Ok(contents_passed && unreleased_passed)
}

fn find_changelog_files(patterns: &[String]) -> Result<Vec<PathBuf>, ActionError> {
    if patterns.is_empty() {
        return Err(ActionError::NoPatterns);
    }
    let mut changelog_files = vec![];
    for pattern in patterns {
        let matches = glob(pattern)
            .map_err(|error| ActionError::Pattern(pattern.clone(), error))?
            .filter_map(Result::ok)
            .filter(|path| path.is_file())
            .collect::<Vec<_>>();
        if matches.is_empty() {
            return Err(ActionError::NoMatches(pattern.clone()));
        }
        for path in matches {
            if !changelog_files.contains(&path) {
                changelog_files.push(path);
            }
        }
    }
    Ok(changelog_files)
}

fn annotate(changelog_file: &std::path::Path, diagnostic: &Diagnostic) {
    let position = diagnostic.position;
    gha::file_error(
        "Invalid changelog",
        &diagnostic.message,
        &Location {
            file: changelog_file,
            start_line: position.start.line,
            start_column: position.start.column,
            end_line: position.end.line,
            end_column: position.end.column,
        },
    );
}

/// Counts the unreleased entries that don't exist in the same change group on the base branch.
/// Every entry is new if the changelog doesn't exist (or isn't valid) on the base branch.
fn count_new_entries(head: &Changes, base: Option<&Changes>) -> usize {
    head.iter()
        .map(|(change_group, items)| {
            let base_items = base.and_then(|base| {
                base.iter()
                    .find(|(base_group, _)| *base_group == change_group)
                    .map(|(_, items)| items)
            });
            items
                .iter()
                .filter(|item| base_items.is_none_or(|base_items| !base_items.contains(item)))
                .count()
        })
        .sum()
}

fn write_step_summary(reports: &[ValidationReport]) -> Result<(), ActionError> {
    let Some(path) = gha::step_summary_file() else {
        return Ok(());
    };
    let summary = reports
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n\n")
        + "\n";
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .and_then(|mut file| file.write_all(summary.as_bytes()))
        .map_err(ActionError::WriteStepSummary)
}

#[derive(Debug)]
enum ActionError {
    Input(InputError),
    NoPatterns,
    Pattern(String, glob::PatternError),
    NoMatches(String),
    ReadChangelog(PathBuf, std::io::Error),
    Git(String),
    WriteStepSummary(std::io::Error),
}

impl From<InputError> for ActionError {
    fn from(error: InputError) -> Self {
        Self::Input(error)
    }
}

impl Display for ActionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ActionError::Input(InputError::InvalidBoolean(name)) => write!(
                f,
                "Input `{name}` must be one of: true | True | TRUE | false | False | FALSE"
            ),
            ActionError::NoPatterns => write!(f, "Input `changelog_files` is empty"),
            ActionError::Pattern(pattern, error) => write!(
                f,
                "Invalid glob pattern `{pattern}` in `changelog_files` input: {error}"
            ),
            ActionError::NoMatches(pattern) => write!(
                f,
                "No changelog files matched `{pattern}` in `changelog_files` input"
            ),
            ActionError::ReadChangelog(path, error) => {
                write!(f, "Failed to read {}: {error}", path.display())
            }
            ActionError::Git(error) => write!(
                f,
                "Failed to read the changelog from the base branch: {error}"
            ),
            ActionError::WriteStepSummary(error) => {
                write!(f, "Failed to write to $GITHUB_STEP_SUMMARY: {error}")
            }
        }
    }
}

struct ValidationReport {
    changelog_file: PathBuf,
    contents_validation: ContentsValidation,
    unreleased_validation: UnreleasedValidation,
}

enum ContentsValidation {
    Skipped,
    Pass,
    Fail(Vec<Diagnostic>),
}

#[derive(Debug, PartialEq)]
enum UnreleasedValidation {
    Skipped,
    /// The number of new entries.
    Checked(usize),
}

const CONTENTS_VALIDATION: &str = "**Is the changelog format valid?**";
const UNRELEASED_VALIDATION: &str = "**Were new entries added to the Unreleased section?**";

impl Display for ValidationReport {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        writeln!(f, "### `{}`\n", self.changelog_file.display())?;

        let contents_status = match self.contents_validation {
            ContentsValidation::Skipped => ":white_circle: Skip",
            ContentsValidation::Pass => ":large_blue_circle: Pass",
            ContentsValidation::Fail(_) => ":red_circle: Fail",
        };
        writeln!(f, "- {CONTENTS_VALIDATION} - {contents_status}")?;

        match self.unreleased_validation {
            UnreleasedValidation::Skipped => {
                writeln!(f, "- {UNRELEASED_VALIDATION} - :white_circle: Skip")
            }
            UnreleasedValidation::Checked(0) => {
                writeln!(f, "- {UNRELEASED_VALIDATION} - :white_circle: No")
            }
            UnreleasedValidation::Checked(count) => writeln!(
                f,
                "- {UNRELEASED_VALIDATION} - :large_blue_circle: Yes ({count})"
            ),
        }?;

        if let ContentsValidation::Fail(diagnostics) = &self.contents_validation {
            writeln!(f)?;
            writeln!(f, "<table>")?;
            writeln!(f, "  <thead>")?;
            writeln!(f, "    <tr>")?;
            writeln!(f, "      <th align=\"right\">Line</th>")?;
            writeln!(f, "      <th align=\"right\">Column</th>")?;
            writeln!(f, "      <th>Error</th>")?;
            writeln!(f, "    </tr>")?;
            writeln!(f, "  </thead>")?;
            writeln!(f, "  <tbody>")?;
            for diagnostic in diagnostics {
                writeln!(f, "    <tr>")?;
                writeln!(
                    f,
                    "      <td align=\"right\">{}</td>",
                    diagnostic.position.start.line
                )?;
                writeln!(
                    f,
                    "      <td align=\"right\">{}</td>",
                    diagnostic.position.start.column
                )?;
                writeln!(
                    f,
                    "      <td><pre>{}</pre></td>",
                    escape_html(&diagnostic.message)
                )?;
                writeln!(f, "    </tr>")?;
            }
            writeln!(f, "  </tbody>")?;
            writeln!(f, "</table>")?;
        }

        Ok(())
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREAMBLE: &str = "# Changelog\n\nAll notable changes to this project will be documented in this file.\n\nThe format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),\nand this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).\n\n## [Unreleased]\n";

    fn changes(unreleased: &str) -> Changes {
        format!("{PREAMBLE}\n{unreleased}")
            .parse::<Changelog>()
            .unwrap()
            .unreleased
            .changes
    }

    #[test]
    fn new_entries_compared_to_base() {
        let base = changes("### Added\n\n- One\n");
        assert_eq!(count_new_entries(&base, Some(&base)), 0);
        assert_eq!(
            count_new_entries(
                &changes("### Added\n\n- One\n- Two\n\n### Fixed\n\n- Three\n"),
                Some(&base)
            ),
            2
        );
        // moving an entry to another change group counts as new
        assert_eq!(
            count_new_entries(&changes("### Fixed\n\n- One\n"), Some(&base)),
            1
        );
        // removing entries isn't adding them
        assert_eq!(count_new_entries(&changes(""), Some(&base)), 0);
    }

    #[test]
    fn every_entry_is_new_without_a_base() {
        assert_eq!(
            count_new_entries(&changes("### Added\n\n- One\n- Two\n"), None),
            2
        );
        assert_eq!(count_new_entries(&changes(""), None), 0);
    }

    #[test]
    fn report_escapes_diagnostics() {
        let diagnostics = "# Changelog\n\n## <1.0.0>\n"
            .parse::<Changelog>()
            .unwrap_err();
        let report = ValidationReport {
            changelog_file: PathBuf::from("CHANGELOG.md"),
            contents_validation: ContentsValidation::Fail(diagnostics),
            unreleased_validation: UnreleasedValidation::Skipped,
        }
        .to_string();
        assert!(report.starts_with(&format!(
            "### `CHANGELOG.md`\n\n- {CONTENTS_VALIDATION} - :red_circle: Fail\n- {UNRELEASED_VALIDATION} - :white_circle: Skip\n"
        )));
        assert!(report.contains("&lt;1.0.0&gt;"), "{report}");
        assert!(!report.contains("<1.0.0>"), "{report}");
    }

    #[test]
    fn report_unreleased_results() {
        let report = |unreleased_validation| {
            ValidationReport {
                changelog_file: PathBuf::from("CHANGELOG.md"),
                contents_validation: ContentsValidation::Pass,
                unreleased_validation,
            }
            .to_string()
        };
        assert!(report(UnreleasedValidation::Checked(0)).contains(":white_circle: No"));
        assert!(report(UnreleasedValidation::Checked(2)).contains(":large_blue_circle: Yes (2)"));
    }

    #[test]
    fn html_escaping() {
        assert_eq!(
            escape_html("<a href=\"x\">&</a>"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;"
        );
    }
}
