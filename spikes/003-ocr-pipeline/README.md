# Spike 003: OCR pipeline

**Question:** Can English OCR run locally for images and scanned PDFs while keeping source files unchanged, and can searchable text-layer PDFs avoid OCR?

**Approach:** Tesseract 5.3.4 + English trained data, `pdftotext` for text-layer extraction, and `pdftoppm` for rasterizing image-only PDFs. For this test, Ubuntu packages were downloaded and unpacked under Hermes scratch; they were not installed system-wide and no binary/model files are committed to this repo.

## Verification

Command pattern:

```sh
TESSERACT=/path/to/tesseract \
TESSDATA_DIR=/path/to/tessdata \
python ocr_probe.py sample.png
```

Observed results:

- Generated PNG: `image-ocr` returned `N8PWM 415880`.
- Scanned one-page PDF: `pdf-raster-ocr` returned `N8SPWM 415880` (one-character OCR error).
- Text-layer PDF: `pdf-text-layer` returned extracted text without invoking OCR.
- The probe compares source bytes before/after extraction and fails if the source changes; all runs passed.

## Limitations

- OCR accuracy is not guaranteed: the scanned PDF sample misread `N8PWM` as `N8SPWM`.
- Linux only. Windows installer/runtime bundling, dependency licensing inventory, language-data packaging, and larger/multi-page PDFs remain unverified.
- The probe writes extracted text to stdout only. Production should store OCR output in the rebuildable local index, not in the source file or synced library.
- The local Tesseract executable showed a libcurl version warning in this host environment; actual OCR completed. Bundling must test against a clean runtime to rule out host library contamination.

## Verdict: PARTIAL

### What worked
- Background-style local pipeline is feasible: use embedded PDF text when present, rasterize image-only PDF pages, OCR images, and keep originals byte-identical.

### What didn't
- Cross-platform bundled runtime and OCR quality were not validated.

### Surprises
- The scanned PDF path worked with the installed `pdftotext`/`pdftoppm` tools and a scratch-unpacked Tesseract package, but the crop/font in the small generated sample was enough to produce one OCR character error.

### Recommendation for the real build
- Keep Tesseract as the candidate engine, but run a representative batch of Craig’s own sample documents (with permission) and package-test Linux/Windows before committing to its bundle size and dependency model. Improve page rotation, deskew, and preprocessing only if the representative corpus shows they are needed.
