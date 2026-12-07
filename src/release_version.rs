use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// The version of a release in [Semantic Versioning](https://semver.org/) format.
#[derive(Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Clone)]
pub struct ReleaseVersion(semver::Version);

/// An error for when the version cannot be parsed into [Semantic Versioning](https://semver.org/) format.
#[derive(Debug, Error)]
#[error("Could not parse version '{0}' as semver.\nReason: {1}")]
pub struct ParseVersionError(String, String);

impl FromStr for ReleaseVersion {
    type Err = ParseVersionError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .parse::<semver::Version>()
            .map(ReleaseVersion)
            .map_err(|e| ParseVersionError(value.to_string(), e.to_string()))
    }
}

impl Display for ReleaseVersion {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<semver::Version> for ReleaseVersion {
    fn from(value: semver::Version) -> Self {
        ReleaseVersion(value)
    }
}

impl From<ReleaseVersion> for semver::Version {
    fn from(value: ReleaseVersion) -> Self {
        value.0
    }
}
