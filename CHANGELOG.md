# Changelog

All notable changes are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). This project is alpha software; interfaces and stored behavior may change before a stable release.

## [Unreleased]

## [0.1.0-alpha.20] - 2027-01-02

### Fixed
- Render Mermaid diagrams with static SVG colors for WebView compatibility and follow the selected light/dark appearance.
- Apply all four color palettes to the app's main surfaces and preserve readable light/dark text in appearance controls.

### Changed
- Bump the app and crate versions to `0.1.0-alpha.20` (Windows MSI numeric version `0.1.0.20`).

## [0.1.0-alpha.18] - 2027-01-02

### Fixed
- Prevent bundled Tesseract OCR child processes from opening Windows console windows during indexing.

### Changed
- Bump the app and crate versions to `0.1.0-alpha.18` (Windows MSI numeric version `0.1.0.18`).

## [0.1.0-alpha.17] - 2027-01-01

### Added
- Add Fieldnotes, Forest, Signal, and Violet accent palettes alongside the existing system/light/dark appearance modes.
- Add a full-screen rendered Markdown preview with an Escape-key exit.
- Add a draggable and keyboard-adjustable source/preview divider, saved per device and constrained so both panes remain usable.

### Changed
- Bump the app and crate versions to `0.1.0-alpha.17` (Windows MSI numeric version `0.1.0.17`).

## [0.1.0-alpha.16] - 2027-01-01

### Added
- Make attachment text extraction opt-in, disabled by default, and configurable in Settings.

### Fixed
- Return from opening a library before initial attachment extraction completes, keeping the UI and other API requests responsive while indexing runs in the background.
- Serialize reindexing across library switches so a delayed scan from the previous library cannot replace the active library's search index.

### Changed
- Bump the app and crate versions to `0.1.0-alpha.16` (Windows MSI numeric version `0.1.0.16`).

## [0.1.0-alpha.15] - 2027-01-01

### Fixed
- Resolve bundled OCR/PDFium files from Tauri's `resources/` directory and retain one initialized PDFium instance so multiple PDFs can be indexed in one app process.
- Bump the app and crate versions to `0.1.0-alpha.15` (Windows MSI numeric version `0.1.0.15`).

## [0.1.0-alpha.14] - 2027-01-01

### Changed
- Rename the public repository and user-facing product branding to Fieldnotes; update the app title, docs, workflow names, and artifact names.
- Preserve the Tauri application identifier and existing app-data location; include `fieldnotes-mcp` while retaining `notes-mcp` as a compatibility alias.
- Declare Debian replacement/conflict relationships so Fieldnotes removes the prior `markdown-notes` package during installation and takes ownership of its shared desktop files.
- Bump the app and crate versions to `0.1.0-alpha.14` (Windows MSI numeric version `0.1.0.14`).

## [0.1.0-alpha.13] - 2027-01-01

### Added
- Add a Settings section with persisted System/Light/Dark appearance selection, active-library and saved-search details, and a lower-right app-version status bar.

## [0.1.0-alpha.12] - 2027-01-01

### Added
- Add a new-note dialog with a title, existing-folder suggestions, and an editable library-relative destination; create nested folders when the note is saved.

### Fixed
- Keep unsaved new-note drafts out of the on-disk refresh loop so the five-second poll does not request a file that has not been saved yet.

## [0.1.0-alpha.11] - 2027-01-01

### Added
- Add desktop search keyboard navigation, a clear-on-Escape path, live result status, and distinct empty-library, no-results, and search-error states.
- Add local per-library saved searches and in-app FTS query syntax guidance.

### Fixed
- Treat literal punctuation-only queries as safe FTS input; document that SQLite punctuation tokenization can still make such searches broad.
- Keep periodic search-query failures in the search error state instead of reporting them as library-refresh failures.
- De-duplicate the initial saved-library refresh under React StrictMode to avoid concurrent opens and a startup `database is locked` error.
- Watch library files to refresh the derived search index after external edits, reconcile periodically as a fallback, and refresh the open desktop note/search results; preserve unsaved local edits and open the resulting conflict copy after save rather than silently replacing either version or leaving repeated saves to create duplicate copies.

### Changed
- Update API and MCP search guidance for literal punctuation and FTS tokenization.
- Realign the delivery roadmap with actual status: Phase 0 runtime/data-safety validation is complete, including Craig’s sign-off of the installed alpha.10 Windows MSI; Phase 1 search is complete on `main` via PR #6, with PR-head Linux and Windows package workflows passing; OCR is implemented on `main` with installed-app runtime validation outstanding; the alpha.9 landing page is delivered ahead of sequence, while settings remain.

## [0.1.0-alpha.10] - 2026-12-31

### Added
- Add shared OCR-backed attachment search for PNG/JPEG/TIFF/BMP/WebP images and PDFs, with locally cached derived text; original files remain unchanged.
- Bundle Tesseract, the pinned English OCR model, and PDFium in the Linux/Windows workflows and MCP artifacts; document third-party licenses and retain vendor-provided PDFium notices.
- Add basic documentation of direct third-party software, platform runtimes, and their licenses in [the third-party license notes](docs/third-party-licenses.md).

### Notes
- Cross-platform package build/runtime verification for OCR is in progress; do not treat the feature as validated until both hosted workflows pass and artifacts are checked.

## [0.1.0-alpha.9] - 2026-12-30

### Added
- Replace the basic home view with a polished local-library landing page, recent-note list, and quick actions for search, note creation, and changing folders.

### Changed
- Bump the alpha version to `0.1.0-alpha.9` (Windows MSI numeric version `0.1.0.9`).

## [0.1.0-alpha.8] - 2026-12-30

### Fixed
- Run potentially slow search/index refresh work on Tokio's blocking pool so a cloud-backed library scan cannot stall unrelated API requests such as health checks.
- Debounce desktop search input to avoid launching a full index refresh for every short pause while typing.
- Cover the `elastic` → `Elasticsearch` prefix behavior through the HTTP API.

### Changed
- Bump the alpha version to `0.1.0-alpha.8` (Windows MSI numeric version `0.1.0.8`).

### Planned
- Follow with OCR/document search, home/settings polish, LAN phone access, and web capture as described in [the product brief](docs/product-brief.md).

## [0.1.0-alpha.7] - 2026-12-30

### Fixed
- Treat a bare single-word search as a token-prefix query so `elastic` finds indexed text such as `Elasticsearch` in the UI, HTTP API, and MCP tool.

### Changed
- Bump the alpha version to `0.1.0-alpha.7` (Windows MSI numeric version `0.1.0.7`).

## [0.1.0-alpha.6] - 2026-12-30

### Added
- Write a process-specific, loopback-only API endpoint manifest for local client discovery and remove it on clean shutdown.
- Reject MCP startup when the configured library path is relative or does not name an existing directory, avoiding accidental creation of a mistyped library.

### Changed
- Expand API and MCP search guidance with startup/configuration steps, query behavior, and operational troubleshooting notes.
- Bump the alpha version to `0.1.0-alpha.6` (Windows MSI numeric version `0.1.0.6`).

## [0.1.0-alpha.5] - 2026-12-30

### Added
- Add search filters for library-relative folders and exact frontmatter tags, ranked snippets, and a responsive desktop search panel.
- Add a local stdio MCP server exposing `search_notes` with the same FTS5 and filter behavior.
- Document the search API, FTS5 query syntax, frontmatter tags, MCP configuration, and security boundaries.

### Changed
- Bump the alpha version to `0.1.0-alpha.5` (Windows MSI numeric version `0.1.0.5`).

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
- No OCR, web clipping, phone web service, or broader MCP note operations yet.
- Windows installation/runtime behavior and OneDrive multi-device synchronization still need hands-on validation.

[Unreleased]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.20...HEAD
[0.1.0-alpha.20]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.16...v0.1.0-alpha.20
[0.1.0-alpha.18]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.17...v0.1.0-alpha.18
[0.1.0-alpha.17]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.16...v0.1.0-alpha.17
[0.1.0-alpha.16]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.15...v0.1.0-alpha.16
[0.1.0-alpha.15]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.14...v0.1.0-alpha.15
[0.1.0-alpha.14]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.11...v0.1.0-alpha.14
[0.1.0-alpha.10]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.9...v0.1.0-alpha.10
[0.1.0-alpha.9]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.8...v0.1.0-alpha.9
[0.1.0-alpha.8]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.7...v0.1.0-alpha.8
[0.1.0-alpha.7]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.6...v0.1.0-alpha.7
[0.1.0-alpha.6]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.5...v0.1.0-alpha.6
[0.1.0-alpha.5]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.4...v0.1.0-alpha.5
[0.1.0-alpha.4]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.3...v0.1.0-alpha.4
[0.1.0-alpha.3]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.2...v0.1.0-alpha.3
[0.1.0-alpha.2]: https://github.com/csharp2a/Fieldnotes/compare/v0.1.0-alpha.1...v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/csharp2a/Fieldnotes/tree/v0.1.0-alpha.1