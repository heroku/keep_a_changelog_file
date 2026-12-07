//! Helpers for reading inputs and issuing workflow commands from a GitHub Action.
//!
//! See <https://docs.github.com/en/actions/reference/workflow-commands-for-github-actions>.

use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

/// Reads the value of an input. GitHub provides inputs (including defaults) to Docker actions as
/// `INPUT_<NAME>` environment variables.
pub(crate) fn get_input(name: &str) -> Option<String> {
    std::env::var(format!(
        "INPUT_{}",
        name.replace(' ', "_").to_ascii_uppercase()
    ))
    .ok()
}

/// Reads an input with one value per line, ignoring blank lines and surrounding whitespace.
pub(crate) fn get_multiline_input(name: &str) -> Vec<String> {
    parse_multiline(&get_input(name).unwrap_or_default())
}

fn parse_multiline(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Reads a boolean input using the values from the YAML 1.2 "Core Schema".
pub(crate) fn get_boolean_input(name: &str) -> Result<bool, InputError> {
    parse_boolean(name, get_input(name).as_deref().map(str::trim))
}

fn parse_boolean(name: &str, value: Option<&str>) -> Result<bool, InputError> {
    match value {
        Some("true" | "True" | "TRUE") => Ok(true),
        Some("false" | "False" | "FALSE") => Ok(false),
        _ => Err(InputError::InvalidBoolean(name.to_string())),
    }
}

#[derive(Debug)]
pub(crate) enum InputError {
    InvalidBoolean(String),
}

/// The location in a file that an annotation applies to.
pub(crate) struct Location<'a> {
    pub(crate) file: &'a Path,
    pub(crate) start_line: usize,
    pub(crate) start_column: usize,
    pub(crate) end_line: usize,
    pub(crate) end_column: usize,
}

pub(crate) fn debug(message: &str) {
    println!("{}", Command::new("debug", message));
}

pub(crate) fn notice(message: &str) {
    println!("{}", Command::new("notice", message));
}

pub(crate) fn error(message: &str) {
    println!("{}", Command::new("error", message));
}

/// Reports an error that is shown as an annotation on the given file location.
pub(crate) fn file_error(title: &str, message: &str, location: &Location) {
    println!(
        "{}",
        Command::new("error", message)
            .property("title", title)
            .property("file", &location.file.to_string_lossy())
            .property("line", &location.start_line.to_string())
            .property("col", &location.start_column.to_string())
            .property("endLine", &location.end_line.to_string())
            .property("endColumn", &location.end_column.to_string())
    );
}

pub(crate) fn step_summary_file() -> Option<PathBuf> {
    std::env::var("GITHUB_STEP_SUMMARY").ok().map(PathBuf::from)
}

/// The URL for viewing a file (relative to the workspace) at the commit that triggered the workflow.
/// `?plain=1` makes GitHub show the source instead of the rendered markdown so lines can be linked.
pub(crate) fn file_url(path: &Path) -> Option<String> {
    let server_url = std::env::var("GITHUB_SERVER_URL").ok()?;
    let repository = std::env::var("GITHUB_REPOSITORY").ok()?;
    let sha = std::env::var("GITHUB_SHA").ok()?;
    let path = path
        .components()
        .filter(|component| *component != std::path::Component::CurDir)
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    Some(format!(
        "{server_url}/{repository}/blob/{sha}/{path}?plain=1"
    ))
}

/// The name of the branch a pull request targets. Only available for pull request events.
pub(crate) fn base_ref() -> Option<String> {
    std::env::var("GITHUB_BASE_REF")
        .ok()
        .filter(|value| !value.is_empty())
}

struct Command {
    name: &'static str,
    message: String,
    properties: Vec<(&'static str, String)>,
}

impl Command {
    fn new(name: &'static str, message: &str) -> Self {
        Self {
            name,
            message: message.to_string(),
            properties: vec![],
        }
    }

    fn property(mut self, key: &'static str, value: &str) -> Self {
        self.properties.push((key, value.to_string()));
        self
    }
}

impl Display for Command {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "::{}", self.name)?;
        for (index, (key, value)) in self.properties.iter().enumerate() {
            let separator = if index == 0 { " " } else { "," };
            write!(f, "{separator}{key}={}", escape_property(value))?;
        }
        write!(f, "::{}", escape_data(&self.message))
    }
}

fn escape_data(data: &str) -> String {
    data.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn escape_property(data: &str) -> String {
    escape_data(data).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_without_properties() {
        assert_eq!(
            Command::new("error", "50% done\nnext line").to_string(),
            "::error::50%25 done%0Anext line"
        );
    }

    #[test]
    fn command_with_properties_is_escaped_once() {
        assert_eq!(
            Command::new("error", "a: b, c")
                .property("title", "Invalid: changelog, really")
                .property("file", "dir/CHANGELOG.md")
                .property("line", "3")
                .to_string(),
            "::error title=Invalid%3A changelog%2C really,file=dir/CHANGELOG.md,line=3::a: b, c"
        );
    }

    #[test]
    fn multiline_values() {
        assert_eq!(
            parse_multiline("  CHANGELOG.md\n\n  buildpacks/*/CHANGELOG.md  \n"),
            vec!["CHANGELOG.md", "buildpacks/*/CHANGELOG.md"]
        );
    }

    #[test]
    fn boolean_values() {
        for value in ["true", "True", "TRUE"] {
            assert!(parse_boolean("x", Some(value)).unwrap());
        }
        for value in ["false", "False", "FALSE"] {
            assert!(!parse_boolean("x", Some(value)).unwrap());
        }
        for value in [Some("yes"), Some(""), None] {
            assert!(parse_boolean("x", value).is_err());
        }
    }
}
