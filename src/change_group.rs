use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// Changes in a release are grouped into one of several types.
#[derive(Debug, Eq, PartialEq, Hash, Clone, Copy)]
pub enum ChangeGroup {
    /// For new features.
    Added,
    /// For changes in existing functionality.
    Changed,
    /// For soon-to-be removed features.
    Deprecated,
    /// For any bug fixes.
    Fixed,
    /// For new removed features.
    Removed,
    /// In case of vulnerabilities.
    Security,
}

impl Display for ChangeGroup {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ChangeGroup::Added => write!(f, "Added"),
            ChangeGroup::Changed => write!(f, "Changed"),
            ChangeGroup::Deprecated => write!(f, "Deprecated"),
            ChangeGroup::Removed => write!(f, "Removed"),
            ChangeGroup::Fixed => write!(f, "Fixed"),
            ChangeGroup::Security => write!(f, "Security"),
        }
    }
}

/// Error for when a change group cannot be parsed.
#[derive(Debug, Error)]
#[error("Could not parse change group '{0}'\nExpected: Added | Changed | Deprecated | Removed | Fixed | Security")]
pub struct ParseChangeGroupError(String);

impl FromStr for ChangeGroup {
    type Err = ParseChangeGroupError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Added" => Ok(ChangeGroup::Added),
            "Changed" => Ok(ChangeGroup::Changed),
            "Deprecated" => Ok(ChangeGroup::Deprecated),
            "Removed" => Ok(ChangeGroup::Removed),
            "Fixed" => Ok(ChangeGroup::Fixed),
            "Security" => Ok(ChangeGroup::Security),
            _ => Err(ParseChangeGroupError(value.to_string())),
        }
    }
}
