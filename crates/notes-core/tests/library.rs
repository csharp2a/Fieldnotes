use notes_core::{SaveOutcome, Vault};
use std::fs;

#[test]
fn search_returns_filename_and_context_for_matching_markdown() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    fs::write(
        vault_path.join("Radio.md"),
        "Antenna analyzer notes and measurements",
    )
    .unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();

    let hits = vault.search("analyzer").unwrap();

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "Radio.md");
    assert_eq!(hits[0].title, "Radio");
    assert!(hits[0].snippet.contains("analyzer"));
}

#[test]
fn single_word_search_matches_token_prefixes() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    fs::write(
        vault_path.join("Cluster Notes.md"),
        "Managing Elasticsearch clusters",
    )
    .unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();

    let hits = vault.search("elastic").unwrap();

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Cluster Notes");
}

#[test]
fn literal_punctuation_queries_do_not_fail_fts_parsing() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    fs::write(
        vault_path.join("C++ Guide.md"),
        "A short guide about C++ radios and notation",
    )
    .unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();

    let hits = vault.search("C++").unwrap();

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "C++ Guide");
}

#[test]
fn next_search_observes_external_file_changes() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    let note = vault_path.join("Radio.md");
    fs::write(&note, "old antenna notes").unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();

    fs::write(&note, "new balun measurements").unwrap();

    assert!(vault.search("old").unwrap().is_empty());
    assert_eq!(vault.search("balun").unwrap().len(), 1);
}

#[test]
fn stale_edit_creates_conflict_copy_without_replacing_current_file() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    let note = vault_path.join("Radio.md");
    fs::write(&note, "base version").unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();
    fs::write(&note, "external version").unwrap();

    let result = vault
        .save_note("Radio.md", "base version", "desktop version")
        .unwrap();

    let SaveOutcome::Conflict { path } = result else {
        panic!("stale edit must report a conflict");
    };
    assert_eq!(fs::read_to_string(&note).unwrap(), "external version");
    assert_eq!(
        fs::read_to_string(vault_path.join(path)).unwrap(),
        "desktop version"
    );
}

#[test]
fn note_paths_cannot_escape_the_library() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    let outside = temp.path().join("secret.md");
    fs::write(&outside, "do not expose").unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();

    assert!(vault.read_note("../secret.md").is_err());
}

struct StubAttachmentExtractor;

impl notes_core::AttachmentTextExtractor for StubAttachmentExtractor {
    fn extract_text(
        &self,
        _path: &std::path::Path,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        Ok("recognized OCR attachment text".to_owned())
    }
}

#[test]
fn search_indexes_ocr_text_for_images_without_modifying_the_image() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    let image = vault_path.join("Scanned label.png");
    let original = b"not really a PNG; the stub extractor makes this test deterministic";
    fs::write(&image, original).unwrap();

    let vault = Vault::open_with_extractor(
        &vault_path,
        temp.path().join("index.sqlite3"),
        std::sync::Arc::new(StubAttachmentExtractor),
    )
    .unwrap();

    let hits = vault.search("recognized").unwrap();

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "Scanned label.png");
    assert_eq!(hits[0].title, "Scanned label");
    assert!(hits[0].snippet.contains("<mark>recognized</mark>"));
    assert_eq!(fs::read(image).unwrap(), original);
}

#[test]
fn disabling_attachment_extraction_clears_cached_ocr_text() {
    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    fs::create_dir_all(&vault_path).unwrap();
    fs::write(vault_path.join("Scanned label.png"), b"fixture").unwrap();
    let index_path = temp.path().join("index.sqlite3");
    let vault = Vault::open_with_extractor(
        &vault_path,
        &index_path,
        std::sync::Arc::new(StubAttachmentExtractor),
    )
    .unwrap();
    assert_eq!(vault.search("recognized").unwrap().len(), 1);

    vault.set_attachment_extractor(None).unwrap();
    vault.clear_attachment_ocr_cache().unwrap();

    let db = rusqlite::Connection::open(index_path).unwrap();
    let cached_rows: i64 = db
        .query_row("SELECT COUNT(*) FROM attachment_ocr", [], |row| row.get(0))
        .unwrap();
    assert_eq!(cached_rows, 0);
    assert!(vault.search("recognized").unwrap().is_empty());
}

fn write_text_pdf(path: &std::path::Path, text: &str) {
    let stream = format!("BT /F1 28 Tf 60 700 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), stream),
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0usize];
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, object).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    fs::write(path, pdf).unwrap();
}

#[test]
fn extracts_text_from_multiple_pdfs_with_one_extractor() {
    let resources = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/src-tauri/resources");
    #[cfg(target_os = "windows")]
    let tesseract = resources.join("ocr/tesseract.exe");
    #[cfg(not(target_os = "windows"))]
    let tesseract = resources.join("ocr/tesseract");
    #[cfg(target_os = "windows")]
    let pdfium = resources.join("pdfium/pdfium.dll");
    #[cfg(target_os = "linux")]
    let pdfium = resources.join("pdfium/libpdfium.so");
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let pdfium = resources.join("pdfium/libpdfium.so");
    let tessdata = resources.join("ocr/tessdata");
    assert!(
        tesseract.is_file(),
        "bundled Tesseract is required for this test"
    );
    assert!(pdfium.is_file(), "bundled PDFium is required for this test");
    assert!(
        tessdata.join("eng.traineddata").is_file(),
        "bundled English model is required for this test"
    );

    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("first.pdf");
    let second = temp.path().join("second.pdf");
    write_text_pdf(&first, "FIELDNOTES FIRST PDF 1842");
    write_text_pdf(&second, "FIELDNOTES SECOND PDF 9286");
    let extractor = notes_core::TesseractPdfiumExtractor::new(tesseract, tessdata, pdfium);

    use notes_core::AttachmentTextExtractor;
    assert!(
        extractor
            .extract_text(&first)
            .unwrap()
            .contains("FIRST PDF 1842")
    );
    assert!(
        extractor
            .extract_text(&second)
            .unwrap()
            .contains("SECOND PDF 9286")
    );
}

#[cfg(unix)]
#[test]
fn save_through_library_symlink_cannot_write_outside_root() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let vault_path = temp.path().join("vault");
    let outside = temp.path().join("outside");
    fs::create_dir_all(&vault_path).unwrap();
    fs::create_dir_all(&outside).unwrap();
    symlink(&outside, vault_path.join("linked")).unwrap();
    let vault = Vault::open(&vault_path, temp.path().join("index.sqlite3")).unwrap();

    assert!(
        vault
            .save_note("linked/new.md", "previous content", "must not escape")
            .is_err()
    );
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}
