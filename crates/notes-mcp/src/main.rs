use notes_core::Vault;
use rmcp::{
    ServiceExt, handler::server::wrapper::Parameters, schemars, tool, tool_router, transport::stdio,
};
use serde::Deserialize;
use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
    process,
    sync::Arc,
};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SearchParams {
    #[schemars(
        description = "SQLite FTS5 search expression, for example antenna or antenna AND analyzer"
    )]
    q: String,
    #[schemars(
        description = "Optional library-relative folder, using forward slashes; includes its subfolders"
    )]
    folder: Option<String>,
    #[schemars(
        description = "Optional exact YAML frontmatter tag; matching is case-insensitive and a leading # is ignored"
    )]
    tag: Option<String>,
    #[schemars(description = "Maximum result count from 1 to 100; defaults to 50")]
    limit: Option<usize>,
}

#[derive(Clone)]
struct NotesMcp {
    vault: Arc<Vault>,
}

#[tool_router(server_handler)]
impl NotesMcp {
    #[tool(
        description = "Search Markdown notes in the configured local library. Returns JSON text with count and ranked results containing path, title, and a highlighted snippet. Use folder and tag for exact filters."
    )]
    async fn search_notes(&self, Parameters(args): Parameters<SearchParams>) -> String {
        let vault = Arc::clone(&self.vault);
        let result = tokio::task::spawn_blocking(move || {
            vault.search_filtered(
                &args.q,
                args.folder.as_deref(),
                args.tag.as_deref(),
                args.limit.unwrap_or(50),
            )
        })
        .await;
        match result {
            Ok(Ok(hits)) => {
                let results = hits
                    .into_iter()
                    .map(|hit| {
                        serde_json::json!({
                            "path": hit.path,
                            "title": hit.title,
                            "snippet": hit.snippet,
                        })
                    })
                    .collect::<Vec<_>>();
                serde_json::to_string_pretty(&serde_json::json!({
                    "count": results.len(),
                    "results": results,
                }))
                .unwrap_or_else(|error| {
                    format!("{{\"error\":\"cannot encode search results: {error}\"}}")
                })
            }
            Ok(Err(error)) => serde_json::json!({ "error": error.to_string() }).to_string(),
            Err(error) => {
                serde_json::json!({ "error": format!("search task failed: {error}") }).to_string()
            }
        }
    }
}

fn open_vault(root: &Path) -> Result<Vault, Box<dyn Error + Send + Sync>> {
    if !root.is_absolute() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "library path must be absolute",
        )
        .into());
    }
    if !root.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("library directory does not exist: {}", root.display()),
        )
        .into());
    }
    let resources = env::current_exe()?
        .parent()
        .unwrap_or(root)
        .join("resources");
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
    if tesseract.is_file() && pdfium.is_file() && tessdata.join("eng.traineddata").is_file() {
        Ok(Vault::open_with_extractor(
            root,
            ":memory:",
            Arc::new(notes_core::TesseractPdfiumExtractor::new(
                tesseract, tessdata, pdfium,
            )),
        )?)
    } else {
        Ok(Vault::open(root, ":memory:")?)
    }
}

async fn run() -> Result<(), Box<dyn Error + Send + Sync>> {
    let root = env::args_os().nth(1).map(PathBuf::from).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "usage: fieldnotes-mcp /absolute/path/to/library",
        )
    })?;
    let vault = open_vault(&root)?;
    let service = NotesMcp {
        vault: Arc::new(vault),
    }
    .serve(stdio())
    .await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::open_vault;
    use std::path::PathBuf;

    #[test]
    fn missing_library_is_rejected_without_creating_a_directory() {
        let root = std::env::temp_dir().join(format!(
            "notes-mcp-missing-library-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(!root.exists());
        assert!(open_vault(&PathBuf::from(&root)).is_err());
        assert!(!root.exists());
    }
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("fieldnotes-mcp: {error}");
        process::exit(1);
    }
}
