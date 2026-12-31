# Third-party software and licenses

Markdown Notes is licensed under the MIT License; see [`LICENSE`](../LICENSE). The project also uses the open-source software listed below. Each component remains under its own license, and applicable copyright and license notices must be preserved when redistributing it.

## Application dependencies

The application uses these direct third-party dependencies:

| Software | Use | License |
|---|---|---|
| Tauri and Tauri plugins | Desktop shell and native dialogs/opening | MIT OR Apache-2.0 |
| React, React DOM, React Markdown, remark-gfm, Mermaid | User interface and Markdown rendering/diagrams | MIT |
| Axum, Tokio, Tower HTTP | Local HTTP API | MIT |
| Serde and Serde JSON | Serialization | MIT OR Apache-2.0 |
| rusqlite / SQLite | Local search index and storage | MIT (rusqlite); SQLite is public domain |
| rmcp | Model Context Protocol server | Apache-2.0 |

The complete dependency versions are recorded in `Cargo.lock` and `apps/desktop/pnpm-lock.yaml`. Those lockfiles also include transitive dependencies, whose individual licenses continue to apply.

## Platform runtimes

| Component | Platform | License / status |
|---|---|---|
| WebKitGTK | Linux | System-provided webview, under BSD/LGPL and other component licenses; not bundled by this project. |
| Microsoft Edge WebView2 Runtime | Windows | Microsoft license terms; free to use, but proprietary and not open source. The app currently relies on the installed runtime rather than bundling it. |

## OCR and PDF support

OCR/PDF tools are not currently included in the application packages. Any future bundled tool or model will be documented here before distribution, including its license. Tesseract and its English model are being considered under Apache-2.0. Poppler is GPL-licensed and is not planned for inclusion under the project’s permissive-license goal.

## Notes

“Free and open source” does not mean “without license conditions.” MIT, Apache-2.0, BSD, and other open-source licenses still have terms, commonly including retaining notices. This short list covers direct application dependencies and platform runtimes; it is not a complete inventory of every transitive package or legal advice. See the lockfiles for the full dependency graph and each package’s license metadata.

## References

- [SQLite copyright and public-domain notice](https://www.sqlite.org/copyright.html)
- [WebKitGTK overview](https://webkitgtk.org/reference/webkit2gtk/stable/overview.html)
- [Microsoft WebView2 license terms](https://developer.microsoft.com/microsoft-edge/api/eula/webview2)
- [Tesseract license](https://github.com/tesseract-ocr/tesseract/blob/main/LICENSE)
- [`tessdata_fast` license](https://github.com/tesseract-ocr/tessdata_fast/blob/main/LICENSE)
- [Poppler project README](https://cgit.freedesktop.org/poppler/poppler/tree/README.md)
