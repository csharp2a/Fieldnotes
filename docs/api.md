# Local API (desktop slice)

The Tauri desktop starts an Axum API on a randomly assigned loopback port. The UI
obtains its base URL through the Tauri `api_base_url` command. Do not expose this
listener to a network interface. The current API has no authentication and is
not suitable for a LAN server; a later server deployment must add authentication
and transport security before binding beyond loopback.

All paths below are relative to that base URL. JSON requests use
`Content-Type: application/json`.

## Health

`GET /api/health` → `200 text/plain` with `ok`.

## Library

`GET /api/library` → `200`:

```json
{"open":false,"root":null}
```

`POST /api/library/open` with `{"path":"/absolute/path/to/library"}` opens a
local folder and rebuilds/uses the per-user search index outside the library.
Returns `200` with `{"open":true,"root":"/canonical/path"}`. Invalid or
non-directory paths return `400`.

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

A successful write returns `204 No Content`. If the on-disk file changed since
it was read, the API leaves that version untouched, writes the submitted version
to a sibling `*.conflict-<timestamp>.md` file, and returns `409`:

```json
{
  "error":"note changed; competing content was preserved",
  "conflict_file":"Radio.conflict-1234567890.md"
}
```

Only relative `.md` paths inside the selected library are accepted. Path
traversal and symlink escapes are rejected. Notes are UTF-8 text.

## Search

`GET /api/search?q=antenna` → `200` with up to 50 ranked results:

```json
[{"path":"Radio.md","title":"Radio","snippet":"...<mark>antenna</mark>..."}]
```

The current implementation indexes note filename and body using SQLite FTS5.
It re-scans/reindexes the library for a search; OCR, metadata filters, and saved
searches are not part of this slice. Invalid FTS syntax returns `400`.

## Versioning and scope

This is an initial local API, not yet a stable compatibility contract. API
versioning, pagination, attachment access, OCR text, authentication, and MCP
adapter behavior remain to be designed before the phone/LAN service is exposed.
