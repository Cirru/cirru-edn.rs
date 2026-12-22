# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.3] - 2026-12-22

### Added

- Wide-read support for compact single-leaf hex buffers (`(buf 01ffa2)`, `(buf |01ffa2)`, and empty `(buf)` / `(buf |)`) while keeping default `format()` / `Display` backward-compatible with `<= 0.8.2` readers.
- Opt-in compact formatters `format_compact` and `Edn::cirru_compact`.
- Exact IEEE-754 safe-integer boundary helpers: `Edn::MAX_SAFE_INT`, `Edn::MIN_SAFE_INT`, `Edn::from_i64_exact`, `Edn::read_i64_exact`, `Edn::from_u64_exact`, and `Edn::read_u64_exact`.

### Fixed

- Eliminated per-byte `Vec` heap allocations in `Edn::Buffer` formatting (`Display` and `assemble_cirru_node`) and multi-leaf buffer decoding.
- Replaced `Edn::Number` `Hash` truncation (`*n as usize`) with canonical IEEE-754 bit hashing (`-0.0` / `+0.0` normalized to `0u64`, canonical NaN) and aligned `PartialEq` / `Ord` so `a == b => hash(a) == hash(b)` holds across negative and fractional numbers in `EdnMapView` and `EdnSetView`.

## [0.7.0] - 2025-12-26

### Changed

- **BREAKING**: Upgraded `cirru_parser` from `0.1.35` to `0.2.0`
  - Parser now provides enhanced error reporting with position information
  - Updated error handling to use new `CirruError` type

### Added

- New error handling system with detailed position information:
  - `EdnError` enum with variants for different error types
  - `Position` struct tracking line, column, and byte offset
  - Four error categories: `ParseError`, `StructureError`, `ValueError`, `DeserializationError`
- Position-aware error messages showing line, column, and byte offset when available
- `ERROR_HANDLING.md` documentation with comprehensive error handling guide
- New `error_demo.rs` example demonstrating various error scenarios
- `EdnError::message()` method to extract error messages
- Helper methods for creating errors: `EdnError::parse()`, `EdnError::structure()`, `EdnError::value()`, `EdnError::deserialization()`

### Improved

- Error messages now include context from `cirru_parser` 0.2.0
- Better error categorization for easier debugging
- All parse errors now use structured `EdnError` type instead of plain strings

### Fixed

- Error handling consistency across all parsing functions

## [0.6.21] - Previous versions

See git history for changes in previous versions.

## [0.7.9] - 2026-07-21

### Changed

- Upgrade `cirru_parser` to `0.2.13`, which adds `focus_cirru_preview` for
  structurally folding large Cirru trees down to just the erroring path and
  a few nearby siblings (instead of dumping the entire tree).
- `EdnError::structure`/`EdnError::value` node previews now use
  `focus_cirru_preview` + `cirru_parser::format` (indented, structural)
  instead of a flat one-liner, so large snapshot files no longer flood error
  output.
- Added `EdnError::structure_focused` for cases where the path used for
  structural folding differs from the path shown in the error header.
- Added `EdnError::wrap_structure` to compose nested "invalid entry in X"
  wrapper errors without re-embedding the inner error's full `Display` text
  (avoids duplicated "Structure error at ..." headers and duplicated node
  previews across nesting levels).

## [0.7.8] - 2026-07-21

### Changed

- Format nested structure/value error paths as `@1.2.3.4`.
- Correct error handling documentation to match the public `EdnError` API.
