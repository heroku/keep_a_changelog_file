# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Added serialization / deserialization of changelogs in [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) format.
- Releases are validated to be ordered from newest to oldest by both version and date.
- Prerelease versions (e.g., `1.0.0-rc.1`) are supported in release headers.
- Added `Position` and `Point` types for locating diagnostics.
- Added `ChangesIter`, `ReleasesIter`, and `ReleasesIntoIter` iterator types.

### Changed

- Writing a parsed changelog preserves its original formatting. Unmodified changelogs are written back out byte-for-byte and modifications reuse the existing list markers, spacing, link order, and line endings.
- `Diagnostic.position` is now this crate's `Position` type instead of the `markdown` crate's type.
- `Changes::iter()` and `Releases::iter()` return iterator types that don't allocate.
- `PromoteUnreleasedError` is now an enum and `Changelog::promote_unreleased` returns an error instead of creating an invalid changelog when the version or date is older than the latest release, or when there are no unreleased changes and the release isn't tagged with `[NO CHANGES]`.
- Release dates must be zero-padded `YYYY-MM-DD` dates.
- `ReleaseVersion` and `ReleaseDate` implement `Ord`. `ReleaseDate`, `ReleaseTag`, and `ChangeGroup` implement `Copy`.
- The minimum supported Rust version is now 1.85.

### Fixed

- Parsing no longer panics on list items containing inline code that wraps across lines.
- Listing "No changes" in a release now suggests using the `[NO CHANGES]` tag, and changes without a change group heading report a single, specific error.
