# Changelog

All notable changes are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). This project is alpha software; interfaces and stored behavior may change before a stable release.

## [Unreleased]

### Planned
- Prioritize polished search next and add the MCP adapter against the stable search API; follow with OCR/document search, home/settings polish, LAN phone access, and web capture as described in [the product brief](docs/product-brief.md).

## [0.1.0-alpha.4] - 2026-12-30

### Changed
- Use storage-neutral startup copy: “Loading your library…” with a notice that loading may take several minutes depending on storage.

## [0.1.0-alpha.3] - 2026-12-30

### Fixed
- Defer restoring and indexing the saved library until after the desktop UI and local API start, preventing a slow OneDrive/FUSE mount from making the app appear hung.
- Run library initialization on a blocking worker so filesystem delays do not stall the async API runtime.

## [0.1.0-alpha.2] - 2026-12-30

### Added
- Add an MIT license for the project source and documentation.
- Show a startup/library loading state while the app checks and reads a selected library; show a visible error if desktop initialization fails.

## [0.1.0-alpha.1] - 2026-12-29

### Added
- Add a local-first Tauri desktop app for Markdown files, with a folder-aware library and remembered library selection.
- Add GFM preview, Mermaid diagrams, local full-text search, and conflict-preserving note saves.
- Add a loopback HTTP API with documentation.
- Add GitHub Actions builds for Linux Debian/AppImage packages and the Windows x64 MSI.

### Known limitations
- No OCR, web clipping, phone web service, or MCP adapter yet.
- Windows installation/runtime behavior and OneDrive multi-device synchronization still need hands-on validation.

[Unreleased]: https://github.com/csharp2a/local-first-markdown-notes/compare/v0.1.0-alpha.4...HEAD
[0.1.0-alpha.4]: https://github.com/csharp2a/local-first-markdown-notes/compare/v0.1.0-alpha.3...v0.1.0-alpha.4
[0.1.0-alpha.3]: https://github.com/csharp2a/local-first-markdown-notes/compare/v0.1.0-alpha.2...v0.1.0-alpha.3
[0.1.0-alpha.2]: https://github.com/csharp2a/local-first-markdown-notes/compare/v0.1.0-alpha.1...v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/csharp2a/local-first-markdown-notes/tree/v0.1.0-alpha.1
