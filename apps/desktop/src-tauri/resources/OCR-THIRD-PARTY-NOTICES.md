# OCR component notices

Markdown Notes packages local OCR/PDF support components for Linux and Windows. These are separate works; the project’s MIT license does not replace their licenses. Preserve these notices and the vendor-provided license files distributed alongside them.

- **Tesseract OCR** — Linux uses the Ubuntu 24.04 package; Windows uses upstream 5.5.6. Apache License 2.0. Upstream: <https://github.com/tesseract-ocr/tesseract>
- **English OCR trained data (`eng.traineddata`)** — `tessdata_fast` commit `88169441a5a6de8aa40939d709b3db1ab4270774`. Apache License 2.0. Upstream: <https://github.com/tesseract-ocr/tessdata_fast>
- **PDFium** — release `chromium/8244`, PDFium 162.0.8244.0. BSD-style 3-clause and Apache License 2.0, with additional bundled third-party components. The matching `pdfium/LICENSE` and `pdfium/licenses/` files are included in the package.
- **`pdfium-render` Rust wrapper** — MIT OR Apache-2.0. Crate: <https://crates.io/crates/pdfium-render>
- **`image` Rust crate** — MIT OR Apache-2.0. Crate: <https://crates.io/crates/image>

Linux Tesseract runtime dependencies are supplied by the Ubuntu package set; the direct package copyright files are included under `ocr/licenses/`. The full dependency graph is not reproduced in this short notice. See [`docs/third-party-licenses.md`](../../../../docs/third-party-licenses.md) for the project’s concise software/license overview. This notice is informational, not legal advice.
