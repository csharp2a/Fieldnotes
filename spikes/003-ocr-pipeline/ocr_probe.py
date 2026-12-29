#!/usr/bin/env python3
"""OCR spike: extract text without modifying the source document."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def run_text(args: list[str]) -> str:
    result = subprocess.run(args, check=True, capture_output=True, text=True)
    return result.stdout


def ocr_image(image: Path, tesseract: str, tessdata: str | None) -> str:
    command = [tesseract, str(image), "stdout", "-l", "eng"]
    if tessdata:
        command.extend(["--tessdata-dir", tessdata])
    return run_text(command).strip()


def extract(path: Path, tesseract: str, tessdata: str | None) -> tuple[str, str]:
    if path.suffix.lower() != ".pdf":
        return ocr_image(path, tesseract, tessdata), "image-ocr"

    embedded = run_text(["pdftotext", str(path), "-"]).strip()
    if embedded:
        return embedded, "pdf-text-layer"

    with tempfile.TemporaryDirectory(prefix="notes-ocr-") as tmp:
        prefix = str(Path(tmp) / "page")
        run_text(["pdftoppm", "-png", "-r", "220", str(path), prefix])
        pages = sorted(Path(tmp).glob("page-*.png"))
        if not pages:
            raise RuntimeError("PDF rasterizer produced no page images")
        text = "\n\n".join(ocr_image(page, tesseract, tessdata) for page in pages)
        return text.strip(), "pdf-raster-ocr"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("document", type=Path)
    parser.add_argument("--tesseract", default=os.environ.get("TESSERACT", "tesseract"))
    parser.add_argument("--tessdata", default=os.environ.get("TESSDATA_DIR"))
    args = parser.parse_args()
    source = args.document.resolve(strict=True)
    before = source.read_bytes()
    text, method = extract(source, args.tesseract, args.tessdata)
    after = source.read_bytes()
    if before != after:
        raise RuntimeError("source document changed during extraction")
    print(json.dumps({"path": str(source), "method": method, "text": text}, indent=2))


if __name__ == "__main__":
    main()
