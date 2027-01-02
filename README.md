# Fieldnotes

A local-first note-taking system built around portable Markdown files and attachments. **Current status: alpha (`0.1.0-alpha.19`).** The desktop app includes Linux and Windows builds, local note operations, title-and-folder-aware note creation, a Settings section with system/light/dark appearance and four accent palettes, library/search details, opt-in attachment text extraction, a lower-right version status bar, a folder-aware library, a recent-notes landing page with quick actions, FTS5 search with folder/tag filters, prefix matching, keyboard navigation, and device-local saved searches, GFM preview with Mermaid, a full-screen rendered preview, a keyboard-adjustable draggable source/preview divider, a loopback API with a local endpoint-discovery file, and a local search-only stdio MCP server. OCR extraction is disabled by default; initial library opening does not wait for attachment extraction. See the [product brief](docs/product-brief.md) for phase status and sequence.

## Project principles

- Markdown files and original attachments are the durable source of truth.
- The user chooses the library folder. The app must not require a proprietary cloud service or paid subscription.
- Linux and Windows desktop use must work offline. A responsive web interface serves phone access over LAN/VPN.
- Search indexes and other derived data must be rebuildable from the library.
- Provide a documented API and MCP integration with shared, consistent search semantics.
- Prefer a polished, configurable interface with a useful landing page over a plugin-assembly experience.

See [the product brief](docs/product-brief.md), [architecture baseline](docs/architecture.md), [local API and search reference](docs/api.md), [MCP setup and tool reference](docs/mcp.md), [third-party software and license inventory](docs/third-party-licenses.md), [build and versioning](docs/building.md), [changelog](CHANGELOG.md), and [spike results](spikes/README.md). Architecture choices remain subject to the recorded validation risks.

## License

This project is licensed under the [MIT License](LICENSE).

## Run the desktop app

Prerequisites are Rust, Node.js/pnpm, and the Tauri platform dependencies for your OS (WebKitGTK on Linux; WebView2 on Windows). From `apps/desktop`:

```sh
pnpm install
pnpm tauri dev
```

Open a folder containing Markdown files. The app shows nested folders, saves the selected library for the next launch, and edits notes in place. The SQLite search index is stored in the platform application-data directory, not in the library. Use `Ctrl+K` to focus search and `Ctrl+S` to save. GFM tables/task lists and Mermaid code fences render in the preview.

## Build and install

Builds are produced by GitHub Actions; do not build release installers locally. See [build documentation](docs/building.md) for workflow artifacts and platform requirements. The Linux workflow provides Debian and AppImage packages; the Windows workflow provides an x64 MSI.

For development only, from `apps/desktop` run `pnpm install` and `pnpm tauri dev`.