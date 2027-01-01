# Product brief

## Purpose

Build a polished personal knowledge and document system that combines the solid, configurable web experience Craig valued in MediaWiki with portable Markdown storage and strong local-first behavior. It should not require a paid subscription or force the user into a vendor-hosted storage platform.

## Users and platforms

- Initially single-user.
- Linux and Windows desktop applications, with offline note reading, editing, and search.
- Responsive browser UI for phone access over LAN or VPN; username/password authentication.
- One always-on home server provides the web interface. Desktop clients also operate independently while offline.
- Normal Linux package and Windows installer are sufficient; installation and updates should be straightforward.

## Data and portability

- One user-selected library/root folder.
- Markdown files and original attachments are canonical. The app may create rebuildable indexes and caches, but these are not required for export or recovery.
- The user handles file synchronization and backup. Follow Craig’s current Obsidian pattern: OneDrive syncs one logical vault to a local folder on each desktop and the home server. Each app reads/writes its local replica; the phone web UI uses the server’s replica. Do not build app-managed cloud sync.
- Watch for external file changes, reload changed notes, and reindex automatically; use periodic reconciliation as well as filesystem notifications.
- Never silently overwrite conflicting edits from multiple devices; write the competing content to a sibling conflict file and flag both versions for manual resolution.
- Note title comes from the filename. Tags live in YAML frontmatter.
- Use standard Markdown links. Support folders as the primary organization and tags as secondary organization; include wiki-style linking/backlinks as a desired product capability, without requiring nonstandard link syntax in stored notes.

## Markdown and editing

- GFM-compatible Markdown, with Mermaid fenced blocks supported and documented.
- Preserve source Markdown even if another renderer does not support an extension.
- Live rendered editing with a way to inspect raw Markdown.
- Support tables, task checkboxes, fenced code blocks, YAML frontmatter, images, and templates.
- Templates are editable and may include starter text and frontmatter.
- Full task-management capability is desired, including due dates and reminders. Due dates use a documented syntax in Markdown task text; the home server schedules reminders and displays in-app alerts to connected clients. No push/email in the first version.

## Capture and documents

- Create a new note with the cursor ready to type; provide global desktop shortcuts and a tray/menubar quick-capture window.
- Support PDFs, scanned documents, images, and web clipping.
- OCR extracts searchable text for indexing; keep originals untouched. PDFs open in the system viewer; in-app PDF viewing/annotation is out of scope for the initial target.
- Web clips become readable Markdown, preserve source URL and capture date, and download referenced images/attachments.
- Initial attachment scope: images and PDFs.

## Search and home

- A polished global search with useful snippets, filters, advanced query syntax, saved searches, and OCR text indexing.
- Landing page initially prioritizes recent notes. The broader product should retain a clean, useful launch experience; exact dashboard controls can evolve later.

## Settings and personalization

- Add a dedicated settings page with practical user-facing preferences.
- Include theme selection (system, light, and dark); keep the initial defaults usable without configuration.
- Treat additional settings as an evolving roadmap item rather than a prerequisite for the current alpha slice.

## Integration and security

- Documented API and MCP integration are day-one requirements. MCP is an adapter over a stable API, not the only automation surface.
- Local username/password for the web interface; LAN/VPN boundary; no app-level library encryption required.
- No public exposure is required.

## Initial proof / vertical slice

1. Open a user-selected library folder.
2. Read and edit a GFM note with live preview/raw-source inspection.
3. Detect external edits and safely reload/reindex.
4. Search note text and show useful results.
5. Exercise the same core note operations through a documented API.

## Delivery roadmap

### Phase 0 — Alpha foundation and reliability (complete)

- The startup path brings up the UI/API before restoring and indexing a saved library, with visible loading/error states. Linux Mint runtime validation on the installed `0.1.0-alpha.10` package passed for a disposable local library: first launch reached the welcome UI; selecting the folder loaded its note; editing and saving showed `Saved` and persisted the Markdown to disk; restarting restored the library and landing page. Temporarily making that folder unavailable produced a visible `No such file or directory` error and the welcome screen; restoring the folder and reopening it recovered the note. Craig’s later MSI sign-off below completes the Phase 0 runtime validation.
- Storage/indexing validation: at Craig’s acceptance, the storage gate was satisfied by successful indexing of a disposable copy of the 87-note `~/csharp-vault` sample on local ext4 inside an Ubuntu 24.04 VM using the installed `0.1.0-alpha.10` DEB payload. The API opened the library with HTTP 200 in 0.069 s and `/api/notes` returned 87 notes. This validates local indexing, not OneDrive/FUSE latency handling; the OneDrive path remains too slow to enumerate reliably and was not used for this accepted check.
- Windows runtime validation: the `0.1.0-alpha.10` x64 MSI build passed GitHub Actions on `main` commit `22f5caf0fe259729cc4a252792ac3775c3710ff2` (run `52989336917`). Craig reports the installed MSI is working perfectly and that all Phase 0 tests are validated. This is user-reported runtime sign-off; CI success is recorded separately from that report.
- Additional Linux checks on the `0.1.0-alpha.9` artifacts: the AppImage launched, and its loopback API opened a disposable copy of `~/csharp-vault`; `/api/notes` returned 87 notes, and after restarting the AppImage the saved library restored in the UI with 87 notes. The GTK folder-chooser path itself was not completed. In the extracted DEB runtime, removing only the isolated derived `index.sqlite3` and restarting rebuilt the index and restored the 88-note library. Creating a unique Markdown file beside (not inside) the DEB test library and searching for its marker returned “No matching notes,” while the library stayed at 88 notes. All checks used disposable copies, not the source vault.
- Historical OneDrive probe: the OneDrive-backed `fuseblk` path did not finish a `find` enumeration within 90 seconds. An AppImage API open request to that path timed out after 25 seconds; the app’s health endpoint still returned `ok`, and the existing 87-note local library remained open and available. This was not used as evidence for the accepted local-indexing check above; it does not establish OneDrive/FUSE open behavior or GTK loading/error UX.
- Protect note data: core/API tests cover external edits and conflict-copy preservation. On commit `455149b`'s Linux DEB payload, exercised from an extracted package against a disposable copy of `~/csharp-vault`, a clean external edit appeared in the open editor with a reload notice; after a competing external edit with a dirty local draft, the app preserved the disk version in the original and saved the local draft to one conflict copy, then switched the editor to that copy. Restarting with the same isolated state restored the library. Missing-index rebuild and a basic outside-root search check are also recorded above. These are historical, package-specific Linux observations; Craig’s later report above closes the Phase 0 validation gates. OneDrive/FUSE latency behavior remains outside the accepted local-indexing check.
- Keep packaging/version metadata, changelog, and CI aligned. CI passing is necessary, but does not replace installed-app runtime checks.

### Phase 1 — Search experience (complete on `main`; merged via PR #6)

- Delivered on `main`: shared local FTS search, folder/tag filters, snippets, single-word prefix matching (so `elastic` finds `Elasticsearch`), documented HTTP search, and a search-only MCP adapter. The API/MCP were delivered early to meet the day-one integration requirement; MCP is not a substitute for the API.
- PR #6 adds Ctrl/Meta+K focus, arrow navigation, Home/End, Enter activation, Escape return/clear, live search status, distinct empty-library/no-results/error states, FTS query guidance, and per-library saved searches stored locally on the device.
- Verification: all 17 desktop JS tests, `cargo test --workspace`, and the desktop TypeScript/Vite build passed. Both hosted Linux package and Windows MSI workflows passed on the exact PR head `3f4597cbfa724395469129489e8a7ce023fd61b1`; the squash merge to `main` is `c7f6049a803bfaf0d13c096b6b2cd1d0990d5799`.
- Native Tauri GUI verification used one app process and isolated XDG state with a disposable local copy of `~/csharp-vault` plus synthetic ranking/navigation notes (90 notes total). Search for `analyzer` returned six results, with the stronger synthetic match first and the weaker match third. The saved `analyzer` search was present after app restart; selecting it restored the query and six results. The earlier startup `database is locked` toast did not recur after the StrictMode startup-refresh de-duplication fix. Native GUI smoke also confirmed Ctrl/Meta+K, ArrowDown, and Home interaction.
- Browser frontend harness verification covered the full navigation boundaries (ArrowDown, Home, ArrowUp back to input, End, Escape), Enter activation, saved query/folder/tag restoration after reload, malformed-query error remaining distinct from refresh errors, and empty-library versus no-results presentation. These checks exercise the frontend against a local API test backend; they are not represented as native Tauri GUI checks.
- Search behavior checks covered phrases, AND/OR/NOT, prefix, Unicode, nested folders, root scoping, punctuation, and ranking. `C++` is accepted without an FTS syntax error, but can match broadly because SQLite tokenizes punctuation as a word separator.

### Phase 2 — OCR and document search (packaging fix merged; opt-in/startup fix in alpha.16 review)

- OCR for supported images and PDFs is implemented on `main` (merged via PR #4). The implementation extracts embedded PDF text first and OCRs image-only pages; it keeps originals unchanged and caches derived text separately.
- The alpha.16 change opens the library before initial indexing completes, and attachment extraction is opt-in from Settings (off by default). Unchanged attachments use cached extraction data when the option is enabled. Reindexing is serialized across library switches so a delayed scan from the prior library cannot replace the active index. Automated local tests verify these behaviors; installed alpha.16 validation remains outstanding.
- Linux and Windows GitHub Actions passed for the OCR implementation commit `52cdd97`, including tests and package builds. Later commits on PR #4 only updated documentation. This verifies compilation/tests and artifact production, not correct behavior in installed desktop apps.
- Installed Linux `0.1.0-alpha.14` validation exposed a packaging-path defect: the app looked for OCR/PDFium directly under the Tauri resource directory, while the DEB installs them in its `resources/` child. The fix branch corrects that lookup and retains a single PDFium instance; a focused resource-path regression test and a two-PDF reuse test both failed before their fixes and pass now.
- A local debug app using the packaged OCR/PDFium files indexed a synthetic image and scanned PDF, extracted a text-layer PDF, and returned matching attachment paths/snippets through the local API. A corrupt PDF did not prevent the library from opening; after replacing it with a valid scan and reopening, its OCR match appeared. The source attachment files remained unchanged. This validates the source-level runtime path and extraction behavior, not an installed package.
- Still needed before calling the phase complete: install the alpha.16 Linux and Windows packages; verify packaged resource lookup and representative image/scanned-PDF/text-layer/error-retry cases in installed apps; exercise opening an attachment hit with the OS viewer. Confirm OCR status/result distinction in the installed UI if not sufficiently visible.

### Phase 3 — Polished home and preferences (core slice complete on `main`; future editor/view work remains)

- Delivered in alpha 0.1.0-alpha.9: a landing page with recent notes and launch actions for search, note creation, and switching libraries.
- Delivered in alpha 0.1.0-alpha.12: title-and-folder-aware note creation with a typed library-relative destination and safe unsaved-draft polling.
- Alpha 0.1.0-alpha.13 adds Settings for the current theme, active library, and saved-search storage, plus a persistent lower-right app-version status bar. System/light/dark appearance is saved per device; additional preferences remain future work.
- Alpha 0.1.0-alpha.14 carries the Fieldnotes product/repository rename. The GitHub repository is now `csharp2a/Fieldnotes`; the desktop Tauri identifier remains `com.csharp2a.markdownnotes` so existing per-user settings and indexes are preserved.
- Later editor/view features: additional color themes/palettes beyond the basic system/light/dark modes; an option to show the rendered preview full-screen; and a draggable split-pane divider to resize the Markdown source and rendered preview areas.
- Keep first-run usable with defaults; settings should clarify behavior, not become a setup tax.

### Phase 4 — LAN web access for phones (not started)

- Add a home-server mode and responsive browser UI for reading, searching, editing, and capturing notes over LAN/VPN.
- Add local authentication and secure session handling; do not expose the service publicly by default.
- Define behavior for the server’s local library replica and its index. Keep the desktop app useful offline.

### Phase 5 — Capture and integrations (not started beyond the existing API/MCP)

- Add web clipping to readable Markdown with source URL/date and downloaded attachments.
- Keep the documented API aligned with new capture capabilities and add integration coverage as workflows expand.
- Add quick capture, templates, backlinks, and task/reminder workflows when the underlying note and sync/conflict behavior is dependable.

### Current sequence correction

The work did jump ahead: the landing page (Phase 3) shipped before Phase 1 search polish, and OCR (Phase 2) was implemented before the Phase 0 reliability checks and remaining Phase 1 work were complete. Phase 0 runtime/data-safety validation and Phase 1 search acceptance are complete on `main`; PR #6 is merged and its PR-head Linux and Windows workflows passed. The core Phase 3 landing/settings slice is also merged on `main` (PRs #8 and #9). Next, complete Phase 2 installed-package OCR validation; additional Phase 3 editor/view items remain future work. The already delivered landing page and API/MCP remain in place; this is a roadmap correction, not a rollback.

## Beta exit criteria

Move from alpha to beta when the agreed core workflows are complete and repeatably usable—not when every roadmap item is finished:

- Linux and Windows installs launch, update, and reopen reliably; slow storage shows progress rather than a blank or stuck window.
- Notes and attachments remain portable, folder-scoped, and recoverable; save, external-edit, conflict, and index-rebuild behavior is tested.
- Search is polished and dependable for Markdown content, and OCR text is searchable for supported images/PDFs.
- The landing page and basic settings (including theme selection) are usable without configuration.
- The intended phone-access path is usable over LAN/VPN with authentication, or explicitly deferred from the beta promise before the beta label is applied.
- Both GitHub platform workflows pass for the exact commit being called beta; release notes and known limitations are current.

## Explicit non-goals for the first implementation slice

- App-managed cloud sync.
- Public internet exposure.
- In-app PDF annotation.
- Multiple libraries.
- Proprietary or database-only note storage.