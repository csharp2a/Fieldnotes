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

### Phase 0 — Alpha foundation and reliability (in progress)

- The startup path brings up the UI/API before restoring and indexing a saved library, with visible loading/error states. Linux Mint runtime validation on the installed `0.1.0-alpha.10` package passed for a disposable local library: first launch reached the welcome UI; selecting the folder loaded its note; editing and saving showed `Saved` and persisted the Markdown to disk; restarting restored the library and landing page. Temporarily making that folder unavailable produced a visible `No such file or directory` error and the welcome screen; restoring the folder and reopening it recovered the note. This is a focused Linux check, not a full reliability sign-off.
- Still needed: complete the controlled delayed/slow-storage check on Linux and hands-on Windows installer validation. On Linux, validate startup, library selection, reopen, save, and recovery; on Windows, repeat those scenarios on the installed MSI. Keep Phase 0 open until both the Linux gaps and Windows checks are closed.
- Additional Linux checks on the `0.1.0-alpha.9` artifacts: the AppImage launched, and its loopback API opened a disposable copy of `~/csharp-vault`; `/api/notes` returned 87 notes, and after restarting the AppImage the saved library restored in the UI with 87 notes. The GTK folder-chooser path itself was not completed. In the extracted DEB runtime, removing only the isolated derived `index.sqlite3` and restarting rebuilt the index and restored the 88-note library. Creating a unique Markdown file beside (not inside) the DEB test library and searching for its marker returned “No matching notes,” while the library stayed at 88 notes. All checks used disposable copies, not the source vault.
- Slow-storage probe: the OneDrive-backed `fuseblk` path did not finish a `find` enumeration within 90 seconds. An AppImage API open request to that path timed out after 25 seconds; the app’s health endpoint still returned `ok`, and the existing 87-note local library remained open and available. This is not a passing slow-storage validation—the OneDrive mount did not complete the open operation, and the GTK loading/error experience was not exercised. Keep this Linux gate open and avoid treating the timeout as app behavior alone.
- Protect note data: core/API tests cover external edits and conflict-copy preservation. The installed alpha.10 probe had shown an open note staying stale after an external edit. On commit `455149b`'s Linux DEB payload, exercised from an extracted package against a disposable copy of `~/csharp-vault`, a clean external edit appeared in the open editor with a reload notice; after a competing external edit with a dirty local draft, the app preserved the disk version in the original and saved the local draft to one conflict copy, then switched the editor to that copy. Restarting with the same isolated state restored the library. Missing-index rebuild and a basic outside-root search check are also recorded above. This does not establish AppImage GTK chooser behavior or AppImage external-change/conflict behavior, Windows behavior, or slow/cloud-backed storage behavior; corrupted-index recovery, broader root-scoping coverage, and broader conflict UX coverage remain open Phase 0 gates.
- Keep packaging/version metadata, changelog, and CI aligned. CI passing is necessary, but does not replace installed-app runtime checks.

### Phase 1 — Search experience (partially delivered; next planned work after Phase 0 validation)

- Delivered on `main`: shared local FTS search, folder/tag filters, snippets, single-word prefix matching (so `elastic` finds `Elasticsearch`), documented HTTP search, and a search-only MCP adapter. The API/MCP were delivered early to meet the day-one integration requirement; MCP is not a substitute for the API.
- Still needed: polish global-search focus/keyboard behavior, ranking and no-results state; add advanced operators and saved searches after the common workflow is solid.
- Verify nested folders, Unicode, punctuation, large libraries, index rebuilds, and root scoping. Current implementation/CI coverage does not establish all of these.

### Phase 2 — OCR and document search (implementation in review; not complete)

- OCR for supported images and PDFs is implemented on `feat/ocr-search` and proposed in PR #4. The implementation extracts embedded PDF text first and OCRs image-only pages; it keeps originals unchanged and caches derived text separately.
- Linux and Windows GitHub Actions passed for the OCR implementation commit `52cdd97`, including tests and package builds. The current PR head adds documentation only. This verifies compilation/tests and artifact production, not correct behavior in installed desktop apps.
- Still needed before calling the phase complete: install and exercise both packages; verify packaged resource lookup and OCR on representative image/scanned-PDF files; confirm readable-PDF text extraction, search-result opening/snippets, and failure/retry behavior. Surface OCR processing/error state and distinguish OCR matches in results if these are not sufficiently visible in the installed app.

### Phase 3 — Polished home and preferences (partially delivered ahead of sequence)

- Delivered in alpha 0.1.0-alpha.9: a landing page with recent notes and launch actions for search, note creation, and switching libraries.
- Still needed: a dedicated settings page with practical preferences, starting with system/light/dark theme selection.
- Keep first-run usable with defaults; settings should clarify behavior, not become a setup tax.

### Phase 4 — LAN web access for phones

- Add a home-server mode and responsive browser UI for reading, searching, editing, and capturing notes over LAN/VPN.
- Add local authentication and secure session handling; do not expose the service publicly by default.
- Define behavior for the server’s local library replica and its index. Keep the desktop app useful offline.

### Phase 5 — Capture and integrations

- Add web clipping to readable Markdown with source URL/date and downloaded attachments.
- Keep the documented API aligned with new capture capabilities and add integration coverage as workflows expand.
- Add quick capture, templates, backlinks, and task/reminder workflows when the underlying note and sync/conflict behavior is dependable.

### Current sequence correction

The work did jump ahead: the landing page (Phase 3) shipped before Phase 1 search polish, and OCR (Phase 2) was implemented before the Phase 0 reliability checks and remaining Phase 1 work were complete. Keep PR #4 separate and do not treat OCR as complete just because CI passed. Resume in this order: finish Phase 0 runtime/data-safety validation; finish the common Phase 1 search workflow; complete Phase 2 installed-package OCR validation; then return to the remaining Phase 3 settings work. The already delivered landing page and API/MCP remain in place; this is a roadmap correction, not a rollback.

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