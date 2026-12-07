//! Reads changelog files from the branch a pull request targets.

use std::path::Path;
use std::process::{Command, Output};

/// Fetches the latest commit of the base branch into `FETCH_HEAD`.
pub(crate) fn fetch(base_ref: &str) -> Result<(), String> {
    let output = git(&["fetch", "--depth", "1", "origin", base_ref])?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Reads a file (relative to the current directory) from the fetched base branch. Returns `None`
/// if the file doesn't exist on the base branch.
pub(crate) fn show_fetched(path: &Path) -> Result<Option<String>, String> {
    let spec = format!("FETCH_HEAD:./{}", path.to_string_lossy());
    if !git(&["cat-file", "-e", &spec])?.status.success() {
        return Ok(None);
    }
    let output = git(&["show", &spec])?;
    if output.status.success() {
        Ok(Some(String::from_utf8_lossy(&output.stdout).to_string()))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

fn git(args: &[&str]) -> Result<Output, String> {
    // The workspace mounted into the action's container is owned by a different user than the
    // one running the action, which git refuses to work with unless it's marked as safe.
    Command::new("git")
        .args(["-c", "safe.directory=*"])
        .args(args)
        .output()
        .map_err(|error| format!("Failed to run git: {error}"))
}
