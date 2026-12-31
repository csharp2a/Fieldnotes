# Third-party software and licenses

This is a short manual inventory of notable software used by the project. It is not a generated transitive-dependency report; the Rust lockfile and pnpm lockfile contain the complete resolved dependency sets.

| Software | Use | License |
|---|---|---|
| Rust `notify` crate (8.2.2) | Filesystem notifications for external library changes | CC0-1.0 |
| Tauri | Desktop shell and installer framework | MIT OR Apache-2.0 |
| React and React DOM | Desktop user interface | MIT |
| React Markdown / remark-gfm | Markdown preview and GFM rendering | MIT |
| Mermaid | Diagram rendering in Markdown preview | MIT |
| SQLite (bundled through `rusqlite`) | Rebuildable local search index | Public domain |
| Linux WebKitGTK / Windows WebView2 | Platform webview runtimes | Platform-provided; see the corresponding upstream license and distribution terms |

The project source is MIT-licensed. Dependency versions and additional transitive packages are recorded in `Cargo.lock` and `apps/desktop/pnpm-lock.yaml`; their licenses remain those of their respective projects. This list is maintained by hand and does not replace upstream license texts or constitute legal advice.

No OCR engine or PDF engine is added by the Phase 0 external-change work. Any later bundled OCR/PDF binaries and their notices must be documented before distribution.
