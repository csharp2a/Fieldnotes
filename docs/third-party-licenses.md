# Third-party software and licenses

Markdown Notes is licensed under the MIT License; see [`LICENSE`](../LICENSE). The project uses the open-source software listed below. Each component remains under its own license, and applicable copyright/license notices must be preserved when redistributing it. This is a short manual inventory, not a generated transitive-dependency report.

## Application dependencies

| Software | Use | License |
|---|---|---|
| Tauri and Tauri plugins | Desktop shell and native dialogs/opening | MIT OR Apache-2.0 |
| React, React DOM, React Markdown, remark-gfm, Mermaid | User interface and Markdown rendering/diagrams | MIT |
| Axum, Tokio, Tower HTTP | Local HTTP API | MIT |
| Serde and Serde JSON | Serialization | MIT OR Apache-2.0 |
| rusqlite / SQLite | Local search index and storage | MIT (rusqlite); SQLite is public domain |
| rmcp | Model Context Protocol server | Apache-2.0 |
| Rust `notify` crate (8.2.2) | Filesystem notifications for external library changes | CC0-1.0 |
| `pdfium-render` | Rust interface to PDFium for PDF text/rasterization | MIT OR Apache-2.0 |
| `image` | PNG encoding of rendered PDF pages for OCR | MIT OR Apache-2.0 |

The complete dependency versions are recorded in `Cargo.lock` and `apps/desktop/pnpm-lock.yaml`. Those lockfiles also include transitive dependencies, whose individual licenses continue to apply.

## Platform runtimes

| Component | Platform | License / status |
|---|---|---|
| WebKitGTK | Linux | System-provided webview, under BSD/LGPL and other component licenses; not bundled by this project. |
| Microsoft Edge WebView2 Runtime | Windows | Microsoft license terms; free to use, but proprietary and not open source. The app currently relies on the installed runtime rather than bundling it. |

## OCR and PDF support

GitHub Actions stages offline OCR/PDF resources into the Linux and Windows desktop packages and MCP artifacts:

| Component | Version/source | License |
|---|---|---|
| Tesseract OCR | Ubuntu 24.04 package on Linux; upstream 5.5.6 Windows installer | Apache-2.0 |
| English model (`eng.traineddata`) | `tessdata_fast`, pinned commit `88169441a5a6de8aa40939d709b3db1ab4270774` | Apache-2.0 |
| PDFium native library | `bblanchon/pdfium-binaries`, Chromium release `chromium/8244` (PDFium 162.0.8244.0) | BSD-style 3-clause and Apache-2.0, plus bundled third-party notices |

The PDFium release archive includes a `LICENSE` and a `licenses/` directory; both are copied into the package. Tesseract and model license/copyright text is also staged, and the Windows Tesseract release SBOM is retained with its runtime. The packaged short notice is [`OCR-THIRD-PARTY-NOTICES.md`](../apps/desktop/src-tauri/resources/OCR-THIRD-PARTY-NOTICES.md). Binary versions and checksums are pinned in the platform workflows. Linux Tesseract comes from the Ubuntu repository and brings dynamic library dependencies; the workflow copies copyright files for bundled runtime libraries when the distro packages provide them, alongside the upstream Tesseract and model licenses. This remains a manual/direct-component inventory rather than a complete automated license audit.

Poppler (GPL) and MuPDF (AGPL or commercial) are not used. The selected OCR/PDF components are free/open-source and permit redistribution under their licenses, subject to retaining the required notices; “free” does not mean literally condition-free.

## Notes

This short list covers direct application dependencies, bundled OCR/PDF components, and platform runtimes; it is not a complete inventory of every transitive package or legal advice. See the lockfiles and vendor-provided notice files for the dependency graph and applicable terms. Verify that generated installers contain the staged notice files before publishing each release.

## References

- [SQLite copyright and public-domain notice](https://www.sqlite.org/copyright.html)
- [WebKitGTK overview](https://webkitgtk.org/reference/webkit2gtk/stable/overview.html)
- [Microsoft WebView2 license terms](https://developer.microsoft.com/microsoft-edge/api/eula/webview2)
- [Tesseract license](https://github.com/tesseract-ocr/tesseract/blob/5.5.6/LICENSE)
- [`tessdata_fast` license](https://github.com/tesseract-ocr/tessdata_fast/blob/88169441a5a6de8aa40939d709b3db1ab4270774/LICENSE)
- [PDFium binary release](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8244)
- [PDFium upstream license](https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE)

The project source is MIT-licensed. This list is maintained by hand and does not replace upstream license texts or constitute legal advice.