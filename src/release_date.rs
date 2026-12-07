use chrono::NaiveDate;
use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// Release dates are in ISO 8601 date format (YYYY-MM-DD)
#[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Copy)]
pub struct ReleaseDate(NaiveDate);

const DATE_FORMAT: &str = "%Y-%m-%d";

impl ReleaseDate {
    /// Creates a [`ReleaseDate`] instance for the current date.
    #[must_use]
    pub fn today() -> Self {
        chrono::Utc::now().into()
    }
}

/// An error for release dates that cannot be parsed.
#[derive(Debug, Error)]
#[error("Could not parse release date '{0}' as YYYY-MM-DD.\nReason: {1}")]
pub struct ParseReleaseDateError(String, String);

impl FromStr for ReleaseDate {
    type Err = ParseReleaseDateError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let date = NaiveDate::parse_from_str(value, DATE_FORMAT)
            .map_err(|e| ParseReleaseDateError(value.to_string(), e.to_string()))?;
        // chrono accepts unpadded values like `2024-1-1` but ISO 8601 requires `2024-01-01`
        if date.format(DATE_FORMAT).to_string() == value {
            Ok(ReleaseDate(date))
        } else {
            Err(ParseReleaseDateError(
                value.to_string(),
                "the year must have four digits and the month and day must have two digits"
                    .to_string(),
            ))
        }
    }
}

impl Display for ReleaseDate {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.format(DATE_FORMAT))
    }
}

impl From<chrono::DateTime<chrono::Utc>> for ReleaseDate {
    fn from(value: chrono::DateTime<chrono::Utc>) -> Self {
        ReleaseDate(value.date_naive())
    }
}

impl From<NaiveDate> for ReleaseDate {
    fn from(value: NaiveDate) -> Self {
        ReleaseDate(value)
    }
}
