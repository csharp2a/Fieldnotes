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

The vertical slice should validate file behavior, offline desktop operation, search, and API boundaries. Add the MCP adapter early against that API; expand to OCR, clipping, and broader UI polish after the file/API boundary is proven.

## Explicit non-goals for the first implementation slice

- App-managed cloud sync.
- Public internet exposure.
- In-app PDF annotation.
- Multiple libraries.
- Proprietary or database-only note storage.