# Spike 002: core API and local search

**Question:** Can a small Rust HTTP API read/write Markdown files, detect edits made outside the API, search through SQLite FTS5, and preserve overlapping edits without overwriting the original?

**Approach:** Axum HTTP routes, rusqlite with bundled SQLite, and a temporary test library. Every search rescans Markdown files in this spike so external edits are visible without a file-watcher implementation.

## Verification

Command: `cargo test --all-targets`

Result: **3 passed, 0 failed**.

- FTS5 returned the matching filename/title and a highlighted snippet.
- An external file edit was visible to the next search.
- An overlapping write returned HTTP 409, preserved the submitted text in a sibling `*.conflict-<timestamp>.md` file, and left the current original untouched.
- Path traversal did not return success.

## Limitations

- Full library rescan on each search is intentionally simple and not suitable for the finished app; production needs change watching plus periodic reconciliation and an incremental index.
- The conflict-copy timestamp naming is a proof only; collision handling, UI resolution, OneDrive conflict files, deletion races, and rename/move cases remain untested.
- No authentication or Windows test in this spike.

## Verdict: VALIDATED

### What worked
- Rust + Axum + SQLite FTS5 works as a local API/index baseline, including FTS5 snippets and ranking.
- A compare-before-write API contract can preserve competing edits as a separate Markdown file.

### What didn't
- No production UI, watcher, auth, or file-sync integration was implemented.

### Surprises
- The FTS5 module was available with the bundled SQLite build without requiring a separate search service.

### Recommendation for the real build
- Keep the API/index boundary. Replace full rescans with a watcher-backed incremental index and periodic reconciliation. Preserve the expected-content/version check for writes and return conflict metadata for the UI.
