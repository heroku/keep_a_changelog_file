# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Widget 9.2.0 (linux-amd64, linux-arm64)

## [3.2.1] - 2026-11-11

### Changed

- Upgraded the `gizmo` dependency to version 2.4. ([#412](https://example.com/acme/widget/pull/412))

### Fixed

- Fixed a crash when `WIDGET_HOME` is unset. ([#410](https://example.com/acme/widget/pull/410))

### Added

- Widget 9.1.3 (linux-amd64, linux-arm64)
- Widget 8.7.2 (linux-amd64, linux-arm64)

## [3.2.0] - 2026-10-29

### Added

- Support the `force` option when declaring a sprocket so the user can control if, when the sprocket is already
  present, it should be skipped or replaced. ([#401](https://example.com/acme/widget/pull/401))
- Support for the `WIDGET_LOG_LEVEL` environment variable to control the verbosity of output.
  ([#398](https://example.com/acme/widget/pull/398))

### Changed

- Updated the display name and keywords to be more consistent with our other
  projects. ([#397](https://example.com/acme/widget/pull/397))

## [3.0.0] - 2026-01-07

### Removed

- Removed support for Gizmo <1.9.2, which reached end of life. ([#350](https://example.com/acme/widget/pull/350))

### Changed

- The compatibility metadata is now declared using `[[targets]]` instead of `[[stacks]]`. ([#349](https://example.com/acme/widget/pull/349))
- Merged functionality from the individual plugins into `acme/widget`, previous `CHANGELOG.md` files are linked below ([#345](https://example.com/acme/widget/pull/345)):
  - [acme/widget-core](https://example.com/acme/widget/blob/v2.4.0/plugins/widget-core/CHANGELOG.md)
  - [acme/widget-cache](https://example.com/acme/widget/blob/v2.4.0/plugins/widget-cache/CHANGELOG.md)
  - [acme/widget-runner](https://example.com/acme/widget/blob/v2.4.0/plugins/widget-runner/CHANGELOG.md)
- Dropped provides for `sprocket`, `gear`, and `cog`. ([#345](https://example.com/acme/widget/pull/345))

## [2.4.0] - 2025-12-20

### Changed

- The line-based parser has been replaced by a parser combinator, the format is now more strict. See [SPEC.md](spec.md) for more details. ([#301](https://example.com/acme/widget/pull/301))
    - Keys starting with spaces now emit a warning
    - Underscore key characters (`_`) are now converted to hyphens (`-`) and emit a warning
    - Invalid keys now error, previously they were ignored

## [2.3.1] - 2025-11-06

### Fixed

- `SprocketNotFound` errors now return a list of suggested sprocket names.
  ([#290](https://example.com/acme/widget/pull/290))
- Pinned the `cog` version to work around an incompatibility with [Gizmo](https://example.com/gizmo) and [Gear](https://example.com/gear) older than 1.2.

## [2.3.0] - 2025-10-10

### Added

- Initial release.

## [1.0.0] - 2025-01-02

### Added

- Prototype release.

[unreleased]: https://example.com/acme/widget/compare/v3.2.1...HEAD
[3.2.1]: https://example.com/acme/widget/compare/v3.2.0...v3.2.1
[3.2.0]: https://example.com/acme/widget/compare/v3.0.0...v3.2.0
[3.0.0]: https://example.com/acme/widget/compare/v2.4.0...v3.0.0
[2.4.0]: https://example.com/acme/widget/compare/v2.3.1...v2.4.0
[2.3.1]: https://example.com/acme/widget/compare/v2.3.0...v2.3.1
[2.3.0]: https://example.com/acme/widget/releases/tag/v2.3.0
