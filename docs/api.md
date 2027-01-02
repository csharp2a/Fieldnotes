# Local API

The Tauri desktop starts an Axum API on a randomly assigned loopback port. The UI obtains its base URL through the Tauri `api_base_url` command. Do not expose this listener to a network interface. The current API has no authentication and is not suitable for a LAN server; a later server deployment must add authentication and transport security before binding beyond loopback.

All paths below are relative to that base URL. JSON requests use `Content-Type: application/json`.

### Finding the base URL

The desktop binds the API only to `127.0.0.1` on an OS-assigned port. To make that changing port discoverable, each running desktop process writes a small JSON descriptor named `api-endpoint-<PID>.json` in Tauri’s application-data directory. The file has this schema:

```json
{
  "schema_version": 1,
  "pid": 1234,
  "base_url": "http://127.0.0.1:43123"
}
```

On Linux the directory is normally `${XDG_DATA_HOME:-$HOME/.local/share}/com.csharp2a.markdownnotes`; on Windows it is `%APPDATA%\com.csharp2a.markdownnotes`. Read a descriptor, then verify the endpoint with `GET /api/health` before using it. If more than one descriptor exists, try each and ignore any whose health check fails; a forced process termination can leave a stale file. A clean shutdown removes that process’s descriptor.

Example on Linux with `jq` and `curl`:

```sh
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/com.csharp2a.markdownnotes"
unset API_BASE
for manifest in "$DATA_DIR"/api-endpoint-*.json; do
  [ -f "$manifest" ] || continue
  API_BASE="$(jq -r 'select(.schema_version == 1) | .base_url' "$manifest")"
  if curl --fail --silent --show-error --max-time 2 "$API_BASE/api/health" >/dev/null; then
    export API_BASE
    break
  fi
done
: "${API_BASE:?Start Fieldnotes or check its API endpoint files}"
```

The descriptor contains no credentials. It is a local discovery aid, not a security token; the API remains unauthenticated and must not be exposed to a network interface. The endpoint is not guaranteed to survive an app restart. The file schema is versioned independently from the API’s future HTTP versioning.

Check the service and library state before issuing requests:

```sh
curl --fail "$API_BASE/api/health"
curl --fail "$API_BASE/api/library"
```

`/api/health` returns `ok`. A library status of `{"open":false,"root":"..."}` means a library was remembered but is not active yet. Open it explicitly before searching:

```sh
curl --fail-with-body -X POST "$API_BASE/api/library/open" \
  -H 'Content-Type: application/json' \
  --data '{"path":"/absolute/path/to/your/library"}'
```

Use an absolute path in the native OS path format (for example, `C:\\Users\\Craig\\Notes` in JSON on Windows). Opening returns after the library and local index database are initialized; the initial Markdown scan then runs on a background worker. Attachment extraction is disabled by default and can be enabled with `POST /api/settings/ocr`. When enabled, new/changed images and PDFs are extracted locally in the background.

## Health

`GET /api/health` → `200 text/plain` with `ok`.

## Library

`GET /api/library` → `200`:

```json
{"open":false,"root":null}
```

`POST /api/library/open` with `{"path":"/absolute/path/to/library"}` opens a local folder and initializes its per-user, per-library search index outside the library. Initial indexing continues in the background, so a successful response does not mean the first scan is complete. Returns `200` with `{"open":true,"root":"/canonical/path"}`. Invalid or non-directory paths return `400`.

## Attachment text extraction

`POST /api/settings/ocr` with `{"enabled":true}` enables local indexing of supported image and PDF attachments; `{"enabled":false}` disables it. Returns `{"enabled":true,"available":true}` when enabled, or `{"enabled":false,"available":false}` if OCR resources are unavailable. The setting is off by default. Enabling schedules an index refresh in the background. Disabling waits for any in-flight refresh to finish and clears attachment-derived text before responding; original files remain unchanged.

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

### External file changes

When the desktop opens a library, the API watches that root recursively and refreshes its derived search index after filesystem notifications. It also reconciles the index every 30 seconds as a fallback for missed notifications or filesystems with limited watcher support. The desktop polls the note list and currently open note every five seconds: a clean editor reloads changed disk content; a dirty editor keeps its draft and warns that saving will preserve the competing disk version as a conflict copy. This behavior is being validated against an installed package; cloud-backed filesystems may deliver delayed events.

## Search

`GET /api/search` accepts these query parameters:

| Parameter | Required | Meaning |
| --- | --- | --- |
| `q` | yes | SQLite FTS5 query over Markdown titles/bodies and, when bundled OCR resources are available, OCR-derived text from supported image/PDF attachments. The relative path is returned but is not itself full-text indexed. An empty/whitespace query returns `[]`. |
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

`path` is relative to the selected library and may identify a Markdown note or a supported image/PDF attachment. `title` is derived from the file name. `snippet` is plain text with `<mark>` and `</mark>` delimiters around matching terms. Treat the snippet as text and render the match segments safely; do not pass it to an HTML injection sink. The desktop app opens note hits in its editor and attachment hits with the operating system’s default viewer.

### Query syntax

Search uses SQLite FTS5 syntax, not GitHub code search or a custom query language:

- `antenna` — a plain single alphanumeric word is treated as a token-prefix search (`antenna*`). For example, `elastic` matches `Elasticsearch`; use a quoted one-word phrase such as `"elastic"` when exact-token matching is intended.
- `antenna analyzer` — implicit AND (both terms); multi-term queries are passed to FTS5 unchanged.
- `antenna AND analyzer`, `antenna OR analyzer`, `antenna NOT analyzer` — boolean operators; `NOT` is binary, e.g. `antenna NOT portable`.
- `"field day"` — exact phrase.
- `antenna*` — prefix match.
- Parentheses group expressions, e.g. `(antenna OR dipole) AND analyzer`.

If a query contains literal punctuation without FTS operators, the server quotes it so it does not fail FTS parsing; SQLite's tokenizer still treats most punctuation as a word separator, so queries like `C++` can match broadly. If the query uses FTS operators and is malformed, the server returns `400` with a JSON error. Clients should URL-encode the whole query string; `curl --get --data-urlencode` does this correctly.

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

The current implementation rescans the library on search. Attachment extraction is opt-in. When enabled, images (`png`, `jpg`/`jpeg`, `tif`/`tiff`, `bmp`, `webp`) and PDFs are extracted when new or when size/modification time changes; extracted text is cached outside the library, so unchanged attachments are not OCRed again. PDF text layers are read directly; scanned pages use Tesseract. Attachments themselves remain byte-identical. OCR errors are skipped for that attachment, so a damaged or unsupported file does not fail the entire search. Initial indexing runs in the background after library open, but searches can wait for an active indexing pass. Search results include matching attachment paths; the desktop opens those files with the OS default viewer. OCR requires the bundled Tesseract executable, English data, and PDFium native library; without them, search remains Markdown-only.

## Versioning and security boundary

This API is an initial local interface, not a stable external compatibility contract. It currently has no API version prefix. The desktop API listens on a random loopback port with no authentication; local programs running as the same user can discover the current URL from the process-specific endpoint manifest. The manifest does not grant access—the API itself still has no authentication. Do not expose it to LAN clients or configure a remote MCP client against it. The API has no direct attachment-download endpoint and does not return OCR text as a separate field. It returns attachment paths and snippets from the shared index. Authentication, HTTP API versioning, pagination, and a LAN service remain future work.
