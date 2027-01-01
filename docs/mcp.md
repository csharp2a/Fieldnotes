# MCP server

The `fieldnotes-mcp` executable is a local Model Context Protocol (MCP) server using the standard input/output (stdio) transport. It exposes one read-only tool, `search_notes`, and calls the same `notes-core` search implementation as the desktop API. When the packaged OCR resources are beside the executable, searches include OCR-derived text from supported images and PDFs. It does not open an HTTP listener, send source files to a hosted service, or modify the library. The artifact also includes `notes-mcp` as a compatibility alias for existing client configurations.

## Build or obtain the executable

Use the GitHub Actions artifacts; this project’s release builds are not built locally. The Linux and Windows workflows package `fieldnotes-mcp` (and the legacy `notes-mcp` alias) plus a sibling `resources/` directory containing the OCR runtime/model and PDFium. Keep that directory beside the executable when copying or configuring the MCP server. See [build instructions](building.md) for artifact details.

The MCP server requires an absolute path to an existing Markdown library directory as its first command-line argument. It rejects relative paths and missing/non-directory paths before opening the vault; a typo will not silently create an empty folder. It builds an in-memory, derived FTS/tag index and does not read the desktop app's selected-library setting. The workflow is configured to place `resources/` beside the MCP executable; keep that directory intact to enable OCR. If the resources are unavailable, search falls back to Markdown only. On delayed filesystems, startup and searches may take time because the shared core currently rescans the library for each search. Keep the path as a separate `args` array element: client launchers pass arguments directly, without a shell interpreting spaces or quoting.

After saving the client configuration, restart or reload that client’s MCP connections. Confirm that `fieldnotes` is listed as connected and that its tool list contains `search_notes`. Then test with a narrow query, for example `q: "analyzer"`, before adding folder/tag filters. If the server fails to start, first check that the executable exists and is runnable, that the configured absolute library path names an existing directory accessible to the client process, and that stderr diagnostics are available in the client’s MCP logs.

## Configure an MCP client

Use the client’s local/stdio server configuration and set the command to the executable’s absolute path. Pass the library path as one argument; do not put the library path into the command string or shell-quote it as part of a combined string.

### Example JSON configuration (Linux)

```json
{
  "mcpServers": {
    "fieldnotes": {
      "command": "/home/your-user/Tools/Fieldnotes/fieldnotes-mcp",
      "args": ["/home/your-user/Notes"]
    }
  }
}
```

### Example JSON configuration (Windows)

```json
{
  "mcpServers": {
    "fieldnotes": {
      "command": "C:\\Users\\YourName\\Tools\\Fieldnotes\\fieldnotes-mcp.exe",
      "args": ["C:\\Users\\YourName\\OneDrive\\Notes"]
    }
  }
}
```

Configuration file location and field names differ among MCP clients. Preserve the same `command` and `args` semantics when translating this example. Use a path visible to the MCP host process. On Windows, JSON requires escaped backslashes as shown; many client UIs accept ordinary Windows paths in separate fields.

The server speaks MCP over stdio. Do not start it as a shell command that captures or redirects stdout: stdout is reserved for protocol messages. Diagnostics are written to stderr. The client should launch one process and keep it alive for its MCP session.

## Tool: `search_notes`

The tool accepts the same search fields as `GET /api/search`:

```json
{
  "q": "antenna AND analyzer",
  "folder": "Projects/Radio",
  "tag": "ham-radio",
  "limit": 20
}
```

- `q` (required): SQLite FTS5 query.
- `folder` (optional): library-relative folder using `/`; includes nested folders.
- `tag` (optional): exact YAML frontmatter tag; case-insensitive, ignores a leading `#`.
- `limit` (optional): defaults to 50 and is clamped from 1 to 100.

The tool returns JSON as MCP text content:

```json
{
  "count": 1,
  "results": [
    {
      "path": "Projects/Radio/Bench.md",
      "title": "Bench",
      "snippet": "Notes for the <mark>antenna</mark> <mark>analyzer</mark> ..."
    }
  ]
}
```

When no notes match, `count` is `0` and `results` is an empty array. Search failures are returned as JSON text with an `error` field; malformed FTS syntax and invalid folder paths are errors, not empty matches. MCP clients should show those errors to the user rather than silently treating them as no results. As with the HTTP API, render snippet match markers safely as text segments, not as untrusted HTML.

### FTS5 query examples

| Intent | Query |
| --- | --- |
| One term | `antenna` (automatically matches token prefixes, like `elastic` → `Elasticsearch`; quote it for exact-token matching) |
| Both terms | `antenna AND analyzer` (multi-term FTS5 query passed unchanged) |
| Either term | `antenna OR dipole` |
| Phrase | `"field day"` |
| Prefix | `antenna*` |
| Grouping | `(antenna OR dipole) AND analyzer` |

The FTS5 syntax is implemented by SQLite; it is not a natural-language query parser. Literal punctuation without operators is quoted to avoid FTS parse errors, but SQLite still tokenizes most punctuation as word separators, so a query like `C++` can match broadly. Malformed operator expressions return an error to the caller. Consult [the API search reference](api.md#search) for full filter, frontmatter, syntax, and error details.

## Security and privacy

The server has read-only search behavior and reads only the library directory passed on its command line. It does not require credentials or an external service. The executable inherits the MCP client's OS permissions, so configure it only with a library you intend that client to read. MCP clients and any connected model may receive note snippets; local transport alone does not prevent a client from sending tool results to a remote model provider. Review the client’s data handling and model configuration before connecting sensitive libraries.

This alpha server provides only search. It cannot list, read, edit, create, delete, or move notes through MCP. It is a stdio process, not a network service, and must not be configured as an HTTP/SSE endpoint. The MCP tool schema and result format may change before the API is declared stable.
