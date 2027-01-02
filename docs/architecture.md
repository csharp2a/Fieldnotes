# Architecture baseline

The baseline is exercised in the Linux desktop slice, with GitHub Actions workflows for Windows MSI and Linux Debian/AppImage. The selected-library and folder-tree paths are implemented. Shared-core OCR-backed attachment indexing has passed automated tests and Craig accepted the installed alpha.16 Linux and Windows builds; the Windows runtime sign-off is limited to the checks performed. The home-server/phone service and clipping remain unimplemented.

## Proposed stack

- **Desktop shell:** Tauri 2 for Linux and Windows. Tauri uses the platform webview; Linux requires WebKitGTK and Windows uses WebView2, so supported distro/runtime packaging must be tested.[1]
- **UI:** shared TypeScript/React interface, responsive in browser and embedded in desktop.
- **Core/API:** Rust library with a documented HTTP API. Desktop starts its local loopback API before restoring a saved library; indexing runs on a blocking worker so a slow cloud-backed filesystem does not prevent the UI from starting. The home server runs the same core/API on LAN/VPN behind username/password authentication.
- **Search:** SQLite FTS5 index per desktop/server instance, stored outside the library and rebuildable from files. FTS5 supports full-text queries, ranking, and snippets.[2]
- **OCR:** Tesseract with the pinned English model; PDFium extracts existing text and rasterizes image-only pages for OCR. OCR output is derived local index data, not written into source attachments. The shared search index caches successful OCR output against each attachment’s size and modification time. Resource staging is configured in GitHub Actions; clean-package/runtime checks remain outstanding.[3]
- **MCP:** separate local stdio process calling the shared `notes-core` search implementation; do not make MCP the core application boundary. The MCP server uses the same FTS semantics as the desktop API.[4]
- **Capture affordances:** use Tauri tray and global-shortcut capabilities for desktop quick capture, subject to platform verification.[5][6]

## Operating model

- **Library:** user-selected root folder containing Markdown and original attachments. Follow Craig’s current Obsidian pattern: OneDrive syncs the same logical library to a local folder on each desktop and the home server; the phone web UI reads/writes the server’s local replica. The app does not implement sync.
- **Offline behavior:** each desktop reads, edits, and searches its local replica without the server. Each device/server maintains a separate local index.
- **External changes:** watch the folder and perform periodic reconciliation; filesystem notifications alone are not sufficient for sync-backed folders.
- **Conflicts:** never silently overwrite overlapping edits. Write the competing content as a sibling conflict file and flag both versions in the app for manual resolution. Also detect and surface OneDrive-created conflict copies.
- **Tasks/reminders:** due dates use a documented syntax in Markdown task text. The home server schedules reminders and shows in-app alerts to connected clients; no push/email in the first version.
- **Desktop API:** bind to loopback only. **Server API:** reachable only over LAN/VPN and requires the web login.

## Confirmed product constraints

- Markdown and attachments are canonical; index and OCR data are disposable derived state.
- GFM-compatible Markdown plus Mermaid fenced blocks; keep source intact.
- Standard Markdown links, folders first, YAML-frontmatter tags, filename as title.
- Phone browser can read, search, edit, and capture files.
- Initial attachments: images and PDFs. PDF viewing/annotation is not required; use the system viewer.
- Search needs useful snippets, filters, advanced queries, and saved searches.

## Remaining design details

1. Pick the exact task due-date syntax and conflict-file naming/resolve workflow.
2. Choose local login/session storage and LAN HTTPS behavior.
3. Verify bundled Tesseract plus PDF text extraction/rasterization on Linux and Windows.
4. Verify Tauri package/runtime requirements and Windows installer behavior.
5. Define vault migration, restore, and malformed/unsupported file handling.

## OneDrive constraint

OneDrive is file synchronization, not a transactional multi-writer database. Files may arrive late, change outside the app, or produce provider-specific conflict copies. Never place a live shared index database in the synced library. Keep indexes local to each app/server instance and rebuild them from Markdown and attachments.

## Sources

[1] https://v2.tauri.app/de/start/prerequisites/ — Tauri v2 prerequisites
[2] https://sqlite.org/fts5.html — SQLite FTS5
[3] https://github.com/tesseract-ocr/tesseract — Tesseract OCR
[4] https://github.com/modelcontextprotocol/python-sdk — Official MCP Python SDK
[5] https://v2.tauri.app/learn/system-tray/ — Tauri system tray
[6] https://v2.tauri.app/plugin/global-shortcut/ — Tauri global shortcut plugin
