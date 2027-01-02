use rusqlite::{Connection, OptionalExtension, params};
use std::{
    error::Error,
    fs, io,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

static REINDEX_LOCK: Mutex<()> = Mutex::new(());

pub trait AttachmentTextExtractor: Send + Sync {
    fn extract_text(&self, path: &Path) -> Result<String, Box<dyn Error + Send + Sync>>;
}

pub struct TesseractPdfiumExtractor {
    tesseract: PathBuf,
    tessdata: PathBuf,
    pdfium_path: PathBuf,
    pdfium: Mutex<Option<pdfium_render::prelude::Pdfium>>,
}

impl TesseractPdfiumExtractor {
    pub fn new(tesseract: PathBuf, tessdata: PathBuf, pdfium: PathBuf) -> Self {
        Self {
            tesseract,
            tessdata,
            pdfium_path: pdfium,
            pdfium: Mutex::new(None),
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.tesseract);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(target_os = "linux")]
        command.env(
            "LD_LIBRARY_PATH",
            self.tesseract
                .parent()
                .unwrap_or(Path::new("."))
                .join("lib"),
        );
        command.env("TESSDATA_PREFIX", &self.tessdata);
        command
    }

    fn ocr_image(&self, image: &Path) -> Result<String, Box<dyn Error + Send + Sync>> {
        let output = self
            .command()
            .arg(image)
            .arg("stdout")
            .arg("-l")
            .arg("eng")
            .arg("--tessdata-dir")
            .arg(&self.tessdata)
            .output()?;
        if !output.status.success() {
            return Err(
                io::Error::other(String::from_utf8_lossy(&output.stderr).into_owned()).into(),
            );
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }

    fn ocr_png(&self, png: &[u8]) -> Result<String, Box<dyn Error + Send + Sync>> {
        use std::io::Write;
        let mut child = self
            .command()
            .arg("stdin")
            .arg("stdout")
            .arg("-l")
            .arg("eng")
            .arg("--tessdata-dir")
            .arg(&self.tessdata)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("could not open Tesseract input"))?
            .write_all(png)?;
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err(
                io::Error::other(String::from_utf8_lossy(&output.stderr).into_owned()).into(),
            );
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }

    fn extract_pdf(&self, path: &Path) -> Result<String, Box<dyn Error + Send + Sync>> {
        use pdfium_render::prelude::*;
        let mut pdfium = self
            .pdfium
            .lock()
            .map_err(|_| io::Error::other("PDFium lock is poisoned"))?;
        if pdfium.is_none() {
            let bindings = Pdfium::bind_to_library(&self.pdfium_path)?;
            *pdfium = Some(Pdfium::new(bindings));
        }
        let pdfium = pdfium
            .as_ref()
            .ok_or_else(|| io::Error::other("PDFium was not initialized"))?;
        let document = pdfium.load_pdf_from_file(path, None)?;
        let mut pages = Vec::new();
        for page in document.pages().iter() {
            let embedded = page.text()?.all();
            if !embedded.trim().is_empty() {
                pages.push(embedded);
                continue;
            }
            let bitmap = page.render_with_config(&PdfRenderConfig::new().set_target_width(1800))?;
            let image = bitmap.as_image()?;
            let mut png = std::io::Cursor::new(Vec::new());
            image.write_to(&mut png, image::ImageFormat::Png)?;
            pages.push(self.ocr_png(png.get_ref())?);
        }
        Ok(pages.join("\n\n").trim().to_owned())
    }
}

impl AttachmentTextExtractor for TesseractPdfiumExtractor {
    fn extract_text(&self, path: &Path) -> Result<String, Box<dyn Error + Send + Sync>> {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        {
            self.extract_pdf(path)
        } else {
            self.ocr_image(path)
        }
    }
}

pub struct Vault {
    root: PathBuf,
    db: Mutex<Connection>,
    extractor: RwLock<Option<Arc<dyn AttachmentTextExtractor>>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub path: String,
    pub title: String,
    pub snippet: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    Conflict { path: String },
}

impl Vault {
    pub fn open(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::open_inner(root, index_path, None)
    }

    pub fn open_with_extractor(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
        extractor: Arc<dyn AttachmentTextExtractor>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::open_inner(root, index_path, Some(extractor))
    }

    /// Open the library database without waiting for the initial filesystem scan.
    /// Call [`Vault::refresh_index`] on a blocking worker to populate the index.
    pub fn open_deferred(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::open_inner_deferred(root, index_path, None)
    }

    /// Open the library database without waiting for initial Markdown or OCR indexing.
    /// Call [`Vault::refresh_index`] on a blocking worker to populate the index.
    pub fn open_with_extractor_deferred(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
        extractor: Arc<dyn AttachmentTextExtractor>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::open_inner_deferred(root, index_path, Some(extractor))
    }

    fn open_inner(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
        extractor: Option<Arc<dyn AttachmentTextExtractor>>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::open_inner_with_indexing(root, index_path, extractor, true)
    }

    fn open_inner_deferred(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
        extractor: Option<Arc<dyn AttachmentTextExtractor>>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::open_inner_with_indexing(root, index_path, extractor, false)
    }

    fn open_inner_with_indexing(
        root: impl AsRef<Path>,
        index_path: impl AsRef<Path>,
        extractor: Option<Arc<dyn AttachmentTextExtractor>>,
        index_on_open: bool,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        fs::create_dir_all(root.as_ref())?;
        fs::create_dir_all(
            index_path
                .as_ref()
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
        )?;
        let root = fs::canonicalize(root)?;
        let db = Connection::open(index_path)?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE VIRTUAL TABLE IF NOT EXISTS note_fts USING fts5(
                 path UNINDEXED, title, body, tokenize='unicode61'
             );
             CREATE TABLE IF NOT EXISTS note_tags (
                 path TEXT NOT NULL,
                 tag TEXT NOT NULL,
                 PRIMARY KEY(path, tag)
             );
             CREATE INDEX IF NOT EXISTS note_tags_tag_idx ON note_tags(tag);
             CREATE TABLE IF NOT EXISTS attachment_ocr (
                 path TEXT PRIMARY KEY,
                 size INTEGER NOT NULL,
                 modified_ns INTEGER NOT NULL,
                 text TEXT NOT NULL
             );",
        )?;
        let vault = Self {
            root,
            db: Mutex::new(db),
            extractor: RwLock::new(extractor),
        };
        if index_on_open {
            vault.reindex()?;
        }
        Ok(vault)
    }

    pub fn list_notes(&self) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        let mut paths = Vec::new();
        collect_notes(&self.root, &self.root, &mut paths)?;
        Ok(paths
            .into_iter()
            .map(|path| to_relative_string(&self.root, &path))
            .collect())
    }

    pub fn read_note(&self, relative_path: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
        let path = self.resolve(relative_path)?;
        let canonical = fs::canonicalize(&path)?;
        self.ensure_inside(&canonical)?;
        Ok(fs::read_to_string(canonical)?)
    }

    pub fn save_note(
        &self,
        relative_path: &str,
        expected_content: &str,
        new_content: &str,
    ) -> Result<SaveOutcome, Box<dyn Error + Send + Sync>> {
        let path = self.resolve(relative_path)?;
        self.ensure_nearest_existing_parent_inside(&path)?;
        if path.exists() {
            let canonical = fs::canonicalize(&path)?;
            self.ensure_inside(&canonical)?;
            let actual = fs::read_to_string(&canonical)?;
            if actual != expected_content {
                let conflict_path = unique_conflict_path(&path)?;
                fs::write(&conflict_path, new_content)?;
                self.reindex()?;
                return Ok(SaveOutcome::Conflict {
                    path: to_relative_string(&self.root, &conflict_path),
                });
            }
        } else if !expected_content.is_empty() {
            let conflict_path = unique_conflict_path(&path)?;
            fs::write(&conflict_path, new_content)?;
            self.reindex()?;
            return Ok(SaveOutcome::Conflict {
                path: to_relative_string(&self.root, &conflict_path),
            });
        }

        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "note path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        self.ensure_inside(&fs::canonicalize(parent)?)?;
        fs::write(&path, new_content)?;
        self.reindex()?;
        Ok(SaveOutcome::Saved)
    }

    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>, Box<dyn Error + Send + Sync>> {
        self.search_filtered(query, None, None, 50)
    }

    /// Refresh the derived search index from canonical files on disk.
    /// Filesystem watchers use this to keep search current before a query arrives.
    pub fn refresh_index(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.reindex()
    }

    /// Enable or disable extraction of text from image and PDF attachments.
    pub fn set_attachment_extractor(
        &self,
        extractor: Option<Arc<dyn AttachmentTextExtractor>>,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        *self
            .extractor
            .write()
            .map_err(|_| io::Error::other("attachment extractor lock poisoned"))? = extractor;
        Ok(())
    }

    /// Remove cached OCR text from the derived index.
    pub fn clear_attachment_ocr_cache(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        let _reindex = REINDEX_LOCK
            .lock()
            .map_err(|_| io::Error::other("reindex lock poisoned"))?;
        self.db
            .lock()
            .map_err(|_| io::Error::other("index lock poisoned"))?
            .execute("DELETE FROM attachment_ocr", [])?;
        Ok(())
    }

    pub fn search_filtered(
        &self,
        query: &str,
        folder: Option<&str>,
        tag: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, Box<dyn Error + Send + Sync>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let folder_prefix = folder
            .filter(|folder| !folder.trim().is_empty())
            .map(normalize_folder_filter)
            .transpose()?;
        let tag = tag
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(normalize_tag);
        self.reindex()?;
        let db = self
            .db
            .lock()
            .map_err(|_| io::Error::other("index lock poisoned"))?;
        let mut statement = db.prepare(
            "SELECT note_fts.path, note_fts.title,
                    snippet(note_fts, 2, '<mark>', '</mark>', '…', 20)
             FROM note_fts
             WHERE note_fts MATCH ?1
               AND (?2 IS NULL OR substr(note_fts.path, 1, length(?2)) = ?2)
               AND (?3 IS NULL OR EXISTS (
                   SELECT 1 FROM note_tags
                   WHERE note_tags.path = note_fts.path AND note_tags.tag = ?3
               ))
             ORDER BY rank
             LIMIT ?4",
        )?;
        let fts_query = normalize_search_query(query);
        let rows = statement.query_map(
            params![fts_query, folder_prefix, tag, limit.clamp(1, 100) as i64],
            |row| {
                Ok(SearchHit {
                    path: row.get(0)?,
                    title: row.get(1)?,
                    snippet: row.get(2)?,
                })
            },
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn resolve(&self, relative_path: &str) -> Result<PathBuf, Box<dyn Error + Send + Sync>> {
        let relative = Path::new(relative_path);
        if relative.as_os_str().is_empty()
            || relative.is_absolute()
            || relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid note path").into());
        }
        if !relative
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "only Markdown notes are supported",
            )
            .into());
        }
        Ok(self.root.join(relative))
    }

    fn ensure_inside(&self, path: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
        if !path.starts_with(&self.root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "path escapes the library",
            )
            .into());
        }
        Ok(())
    }

    fn ensure_nearest_existing_parent_inside(
        &self,
        path: &Path,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let mut ancestor = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "note path has no parent")
        })?;
        while !ancestor.exists() {
            ancestor = ancestor.parent().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "note path has no existing ancestor",
                )
            })?;
        }
        self.ensure_inside(&fs::canonicalize(ancestor)?)
    }

    fn reindex(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        let _reindex = REINDEX_LOCK
            .lock()
            .map_err(|_| io::Error::other("reindex lock poisoned"))?;
        let mut paths = Vec::new();
        collect_documents(&self.root, &self.root, &mut paths)?;
        let mut documents = Vec::new();
        let mut tags = Vec::new();
        let mut attachment_cache = Vec::new();

        for path in paths {
            let relative = to_relative_string(&self.root, &path);
            let title = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if is_markdown(&path) {
                let content = fs::read_to_string(&path)?;
                tags.extend(
                    frontmatter_tags(&content)
                        .into_iter()
                        .map(|tag| (relative.clone(), tag)),
                );
                documents.push((relative, title, content));
            } else if let Some(extractor) = self
                .extractor
                .read()
                .map_err(|_| io::Error::other("attachment extractor lock poisoned"))?
                .clone()
            {
                let metadata = fs::metadata(&path)?;
                let size = metadata.len() as i64;
                let modified_ns = metadata
                    .modified()
                    .unwrap_or(UNIX_EPOCH)
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as i64;
                let cached = {
                    let db = self
                        .db
                        .lock()
                        .map_err(|_| io::Error::other("index lock poisoned"))?;
                    db.query_row(
                        "SELECT text FROM attachment_ocr WHERE path = ?1 AND size = ?2 AND modified_ns = ?3",
                        params![relative, size, modified_ns],
                        |row| row.get::<_, String>(0),
                    ).optional()?
                };
                let text = match cached {
                    Some(text) => Some(text),
                    None => extractor.extract_text(&path).ok(),
                };
                if let Some(text) = text {
                    if !text.is_empty() {
                        documents.push((relative.clone(), title, text.clone()));
                    }
                    attachment_cache.push((relative, size, modified_ns, text));
                }
            }
        }

        let mut db = self
            .db
            .lock()
            .map_err(|_| io::Error::other("index lock poisoned"))?;
        let transaction = db.transaction()?;
        transaction.execute("DELETE FROM note_fts", [])?;
        transaction.execute("DELETE FROM note_tags", [])?;
        for (path, title, content) in documents {
            transaction.execute(
                "INSERT INTO note_fts(path, title, body) VALUES (?1, ?2, ?3)",
                params![path, title, content],
            )?;
        }
        for (path, tag) in tags {
            transaction.execute(
                "INSERT OR IGNORE INTO note_tags(path, tag) VALUES (?1, ?2)",
                params![path, tag],
            )?;
        }
        for (path, size, modified_ns, text) in attachment_cache {
            transaction.execute(
                "INSERT INTO attachment_ocr(path, size, modified_ns, text) VALUES (?1, ?2, ?3, ?4)\n                 ON CONFLICT(path) DO UPDATE SET size=excluded.size, modified_ns=excluded.modified_ns, text=excluded.text",
                params![path, size, modified_ns, text],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}

fn normalize_search_query(query: &str) -> String {
    let trimmed = query.trim();
    if !trimmed.is_empty() && trimmed.chars().all(char::is_alphanumeric) {
        return format!("{trimmed}*");
    }

    let contains_fts_syntax = trimmed.contains(['"', '*', '(', ')'])
        || trimmed.split_whitespace().any(|token| {
            matches!(
                token.trim_matches(['(', ')']).to_ascii_uppercase().as_str(),
                "AND" | "OR" | "NOT" | "NEAR"
            )
        });
    let has_literal_punctuation = trimmed
        .chars()
        .any(|character| !character.is_alphanumeric() && !character.is_whitespace());

    if has_literal_punctuation && !contains_fts_syntax {
        format!("\"{trimmed}\"")
    } else {
        query.to_owned()
    }
}

fn normalize_folder_filter(folder: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
    let folder = folder.trim();
    if folder.is_empty()
        || folder.starts_with('/')
        || folder.contains('\\')
        || folder
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid folder filter").into());
    }
    Ok(format!("{}/", folder.trim_end_matches('/')))
}

fn normalize_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('#').to_lowercase()
}

fn frontmatter_tags(content: &str) -> Vec<String> {
    let mut lines = content.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Vec::new();
    }

    let mut tags = Vec::new();
    let mut reading_list = false;
    for line in lines {
        let line = line.trim();
        if line == "---" {
            break;
        }
        if let Some(value) = line.strip_prefix("tags:") {
            reading_list = true;
            let value = value.trim();
            let value = value
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
                .unwrap_or(value);
            for tag in value.split(',').map(clean_frontmatter_tag) {
                if !tag.is_empty() {
                    tags.push(normalize_tag(&tag));
                }
            }
        } else if reading_list {
            if let Some(value) = line.strip_prefix("-") {
                let tag = clean_frontmatter_tag(value);
                if !tag.is_empty() {
                    tags.push(normalize_tag(&tag));
                }
            } else if !line.is_empty() {
                reading_list = false;
            }
        }
    }
    tags.sort();
    tags.dedup();
    tags
}

fn clean_frontmatter_tag(tag: &str) -> String {
    tag.trim()
        .trim_matches(['\'', '"'])
        .trim()
        .trim_start_matches('#')
        .to_owned()
}

fn collect_notes(
    root: &Path,
    directory: &Path,
    output: &mut Vec<PathBuf>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_notes(root, &path, output)?;
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            let canonical = fs::canonicalize(&path)?;
            if canonical.starts_with(root) {
                output.push(canonical);
            }
        }
    }
    output.sort();
    Ok(())
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

fn is_extractable_attachment(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ["png", "jpg", "jpeg", "tif", "tiff", "bmp", "webp", "pdf"]
            .iter()
            .any(|candidate| extension.eq_ignore_ascii_case(candidate))
    })
}

fn collect_documents(
    root: &Path,
    directory: &Path,
    output: &mut Vec<PathBuf>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_documents(root, &path, output)?;
        } else if file_type.is_file() && (is_markdown(&path) || is_extractable_attachment(&path)) {
            let canonical = fs::canonicalize(&path)?;
            if canonical.starts_with(root) {
                output.push(canonical);
            }
        }
    }
    output.sort();
    Ok(())
}

fn to_relative_string(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn unique_conflict_path(path: &Path) -> Result<PathBuf, Box<dyn Error + Send + Sync>> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "note path has no parent"))?;
    fs::create_dir_all(parent)?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    for counter in 0..1000 {
        let suffix = if counter == 0 {
            String::new()
        } else {
            format!("-{counter}")
        };
        let filename = if extension.is_empty() {
            format!("{stem}.conflict-{stamp}{suffix}.md")
        } else {
            format!("{stem}.conflict-{stamp}{suffix}.{extension}")
        };
        let candidate = parent.join(filename);
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a conflict filename",
    )
    .into())
}

#[cfg(windows)]
#[cfg(test)]
mod windows_console_tests {
    use super::*;
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleWindow() -> *mut c_void;
    }

    #[test]
    fn tesseract_child_has_no_console_window() {
        const CHILD_PROBE: &str = "FIELDNOTES_OCR_CONSOLE_PROBE";
        if std::env::var_os(CHILD_PROBE).is_some() {
            let console = unsafe { GetConsoleWindow() };
            assert!(
                console.is_null(),
                "OCR child inherited or created a console window"
            );
            return;
        }

        let executable = std::env::current_exe().expect("test executable path");
        let extractor = TesseractPdfiumExtractor::new(executable, PathBuf::new(), PathBuf::new());
        let child = extractor
            .command()
            .args([
                "--exact",
                "windows_console_tests::tesseract_child_has_no_console_window",
                "--nocapture",
            ])
            .env(CHILD_PROBE, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn child console probe");
        let output = child.wait_with_output().expect("wait for child probe");
        assert!(
            output.status.success(),
            "child console probe failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
