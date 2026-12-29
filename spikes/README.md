# Validation spikes

| ID | Question | Current result |
|---|---|---|
| 001 | Can Tauri 2 build a React/TypeScript desktop shell on Craig’s Linux host? | Partial: Linux build and packages succeed; Windows, tray, and shortcut tests remain; see [spike 001](001-tauri-shell/README.md). |
| 002 | Can Rust/Axum + SQLite FTS5 provide the local file/API/search boundary and safe conflict copy? | Validated by 3 passing tests; see [spike 002](002-core-api-search/README.md). |
| 003 | Can local OCR index images and scanned PDFs without modifying sources? | Partial; text-layer and scanned paths work on Linux, but one OCR character error and Windows bundling remain; see [spike 003](003-ocr-pipeline/README.md). |

Spikes are evidence for architecture decisions, not production modules. Production code should be designed separately after the risks are understood.
