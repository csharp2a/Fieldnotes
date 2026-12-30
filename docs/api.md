# Local API

The Tauri desktop starts an Axum API on a randomly assigned loopback port. The UI obtains its base URL through the Tauri `api_base_url` command. Do not expose this listener to a network interface. The current API has no authentication and is not suitable for a LAN server; a later server deployment must add authentication and transport security before binding beyond loopback.

All paths below are relative to that base URL. JSON requests use `Content-Type: application/json`.

### Finding the base URL

The desktop binds the API to `127.0.0.1` on an OS-assigned port, so the port changes between launches. The UI gets the URL by invoking the Tauri `api_base_url` command and sets `window.__NOTES_API__` during startup. In a development build, inspect `window.__NOTES_API__` in the desktop webview’s developer console and use that value as `API_BASE` for the examples below. This is a developer/debug access path, not a supported discovery mechanism for third-party programs or a documented interface in packaged builds. There is currently no CLI option, fixed port, or external discovery endpoint. Do not guess the port or expose the listener to the LAN.

After setting the base URL, confirm the service is reachable and check library state:

```sh
export API_BASE='http://127.0.0.1:REPLACE_WITH_CURRENT_PORT'
curl --fail "$API_BASE/api/health"
curl --fail "$API_BASE/api/library"
```

`/api/health` returns `ok`. A library status of `{"open":false,"root":"..."}` means a library was remembered but is not active yet. Open it explicitly before searching:

```sh
curl --fail-with-body -X POST "$API_BASE/api/library/open" \
  -H 'Content-Type: application/json' \
  --data '{"path":"/absolute/path/to/your/library"}'
```

Use an absolute path in the native OS path format (for example, `C:\\Users\\Craig\\Notes` in JSON on Windows). Opening a library can take time because the current implementation walks and indexes its Markdown files.

## Health

`GET /api/health` → `200 text/plain` with `ok`.

## Library

`GET /api/library` → `200`:

```json
{"open":false,"root":null}
```

`POST /api/library/open` with `{"path":"/absolute/path/to/library"}` opens a local folder and rebuilds/uses the per-user search index outside the library. Returns `200` with `{"open":true,"root":"/canonical/path"}`. Invalid or non-directory paths return `400`.

## Notes

`GET /api/notes` → `200` with objects containing library-relative Markdown paths:

```json
[{"path":"Radio.md"}, {"path":"Projects/Station.md"}]
```

`GET /api/notes/{path}` → `200` with `{"path":"Radio.md","content":"..."}`.

`PUT /api/notes/{path}` requires the content originally read and the replacement:

```json
{"expected_content":"old text","content":"new text"}
```

A successful write returns `204 No Content`. If the on-disk file changed since it was read, the API leaves that version untouched, writes the submitted version to a sibling `*.conflict-<timestamp>.md` file, and returns `409`:

```json
{
  "error":"note changed; competing content was preserved",
  "conflict_file":"Radio.conflict-1234567890.md"
}
```

Only relative `.md` paths inside the selected library are accepted. Path traversal and symlink escapes are rejected. Notes are UTF-8 text.

## Search

`GET /api/search` accepts these query parameters:

| Parameter | Required | Meaning |
| --- | --- | --- |
| `q` | yes | SQLite FTS5 query over note title and body. The relative path is returned but is not itself full-text indexed. An empty/whitespace query returns `[]`. |
| `folder` | no | Library-relative folder using `/`; includes notes in its nested subfolders. |
| `tag` | no | Exact YAML frontmatter tag; case-insensitive. A leading `#` is ignored. |
| `limit` | no | Maximum results, default 50, clamped to 1–100. |

Example:

```sh
curl --get "$API_BASE/api/search" \
  --data-urlencode 'q=antenna AND analyzer' \
  --data-urlencode 'folder=Projects/Radio' \
  --data-urlencode 'tag=ham-radio' \
  --data-urlencode 'limit=20'
```

A successful response is an array, ordered by FTS5 relevance:

```json
[
  {
    "path":"Projects/Radio/Bench.md",
    "title":"Bench",
    "snippet":"Notes for the <mark>antenna</mark> <mark>analyzer</mark> ..."
  }
]
```

`path` is relative to the selected library. `title` is derived from the Markdown filename. `snippet` is plain text with `<mark>` and `</mark>` delimiters around matching terms. Treat the snippet as text and render the match segments safely; do not pass it to an HTML injection sink. The desktop app parses these markers into text nodes and styled elements.

### Query syntax

Search uses SQLite FTS5 syntax, not GitHub code search or a custom query language:

- `antenna` — match a term.
- `antenna analyzer` — implicit AND (both terms).
- `antenna AND analyzer`, `antenna OR analyzer`, `antenna NOT analyzer` — boolean operators; `NOT` is binary, e.g. `antenna NOT portable`.
- `"field day"` — exact phrase.
- `antenna*` — prefix match.
- Parentheses group expressions, e.g. `(antenna OR dipole) AND analyzer`.

If the query is malformed, the server returns `400` with a JSON error. Clients should URL-encode the whole query string; `curl --get --data-urlencode` does this correctly.

### Folder filter

Folder filters are relative to the opened library and use forward slashes on every platform. `folder=Projects` includes `Projects/Note.md` and `Projects/Radio/Note.md`, but not `Projects-old/Note.md`. Omit the parameter or pass an empty value to search all folders. Absolute paths, backslashes, empty path components, `.` and `..` are invalid and return `400`.

### Tag filter

Tags are read from YAML frontmatter at the beginning of each Markdown note. Supported forms are:

```yaml
---
tags: [ham-radio, field-day]
---
```

```yaml
---
tags:
  - ham-radio
  - field-day
---
```

```yaml
---
tags: ham-radio
---
```

Matching is exact, case-insensitive, and ignores a leading `#`. The `tag` filter does not match a tag mentioned only in the note body. Broader YAML features, nested metadata, and inline aliases are not interpreted in this alpha. Omit `tag` to disable the filter.

### Errors and performance

- `404` — no library is currently open.
- `400` — malformed FTS5 syntax or invalid folder filter.
- `500` — an unexpected index or filesystem failure.

The current implementation scans and rebuilds the derived FTS/tag index on search. The index is local app data and rebuildable; Markdown remains canonical. Large or cloud-synced libraries can therefore take time, and results reflect files available to the local filesystem at query time. OCR text and saved searches are not included yet.

## Versioning and security boundary

This API is an initial local interface, not a stable external compatibility contract. It currently has no API version prefix. The desktop API listens on a random loopback port with no authentication; only the desktop app can reliably discover that port today. Do not expose it to LAN clients or configure a remote MCP client against it. Authentication, API versioning, pagination, attachment access, OCR text, and a LAN service remain future work.
