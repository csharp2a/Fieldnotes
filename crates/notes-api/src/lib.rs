use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, Method, StatusCode, header::CONTENT_TYPE},
    response::IntoResponse,
    routing::{get, post},
};
use notes_core::{SaveOutcome, Vault};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    path::{Path as FsPath, PathBuf},
    sync::{Arc, RwLock, mpsc},
    thread,
    time::Duration,
};
use tower_http::cors::CorsLayer;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ApiEndpointManifest {
    pub schema_version: u32,
    pub pid: u32,
    pub base_url: String,
}

pub fn write_endpoint_manifest(
    path: &FsPath,
    manifest: &ApiEndpointManifest,
) -> std::io::Result<()> {
    if manifest.schema_version != 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsupported API endpoint manifest version",
        ));
    }
    let address = manifest
        .base_url
        .strip_prefix("http://")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid API URL"))?
        .parse::<std::net::SocketAddr>()
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid API URL"))?;
    if !address.ip().is_loopback() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "API endpoint manifest must point to loopback",
        ));
    }

    let parent = path.parent().unwrap_or_else(|| FsPath::new("."));
    std::fs::create_dir_all(parent)?;
    let temporary = path.with_extension(format!("json.{}.tmp", manifest.pid));
    let bytes = serde_json::to_vec(manifest).map_err(std::io::Error::other)?;
    std::fs::write(&temporary, bytes)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(temporary);
        return Err(error);
    }
    Ok(())
}

pub fn remove_endpoint_manifest(path: &FsPath, expected_pid: u32) -> std::io::Result<bool> {
    let manifest = match std::fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice::<ApiEndpointManifest>(&bytes).map_err(std::io::Error::other)?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if manifest.pid != expected_pid {
        return Ok(false);
    }
    std::fs::remove_file(path)?;
    Ok(true)
}

#[derive(Clone)]
pub struct ApiState {
    index_path: Arc<PathBuf>,
    extractor: Option<Arc<dyn notes_core::AttachmentTextExtractor>>,
    active: Arc<RwLock<Option<Arc<ActiveLibrary>>>>,
    saved_root: Arc<RwLock<Option<PathBuf>>>,
}

struct ActiveLibrary {
    root: PathBuf,
    vault: Arc<Vault>,
    _watcher: Option<RecommendedWatcher>,
    _monitor_keepalive: mpsc::Sender<()>,
}

#[derive(Deserialize)]
struct OpenLibraryRequest {
    path: PathBuf,
}

#[derive(Serialize)]
struct LibraryStatus {
    open: bool,
    root: Option<PathBuf>,
}

#[derive(Serialize)]
struct NoteSummary {
    path: String,
}

#[derive(Serialize)]
struct Note {
    path: String,
    content: String,
}

#[derive(Deserialize)]
struct SaveRequest {
    expected_content: String,
    content: String,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    folder: Option<String>,
    tag: Option<String>,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct SearchResponseHit {
    path: String,
    title: String,
    snippet: String,
}

#[derive(Serialize)]
struct ConflictResponse {
    error: &'static str,
    conflict_file: String,
}

#[derive(Serialize)]
struct ApiError {
    error: String,
}

impl ApiState {
    pub fn new(index_path: PathBuf) -> Self {
        Self::new_inner(index_path, None)
    }

    pub fn with_attachment_extractor(
        index_path: PathBuf,
        extractor: Arc<dyn notes_core::AttachmentTextExtractor>,
    ) -> Self {
        Self::new_inner(index_path, Some(extractor))
    }

    fn new_inner(
        index_path: PathBuf,
        extractor: Option<Arc<dyn notes_core::AttachmentTextExtractor>>,
    ) -> Self {
        let saved_root = load_saved_library_path(&index_path);
        Self {
            index_path: Arc::new(index_path),
            extractor,
            active: Arc::new(RwLock::new(None)),
            saved_root: Arc::new(RwLock::new(saved_root)),
        }
    }
}

fn saved_library_path(index_path: &std::path::Path) -> PathBuf {
    index_path.with_file_name("library-path")
}

fn load_saved_library_path(index_path: &std::path::Path) -> Option<PathBuf> {
    let saved = std::fs::read(saved_library_path(index_path)).ok()?;
    serde_json::from_slice(&saved).ok()
}

fn save_library_root(
    index_path: &PathBuf,
    root: &PathBuf,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let path = saved_library_path(index_path);
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;
    std::fs::write(path, serde_json::to_vec(root)?)?;
    Ok(())
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/library", get(library_status))
        .route("/api/library/open", post(open_library))
        .route("/api/notes", get(list_notes))
        .route("/api/notes/{*path}", get(read_note).put(save_note))
        .route("/api/search", get(search_notes))
        .layer(
            CorsLayer::new()
                .allow_origin([
                    HeaderValue::from_static("tauri://localhost"),
                    HeaderValue::from_static("http://tauri.localhost"),
                    HeaderValue::from_static("https://tauri.localhost"),
                    HeaderValue::from_static("http://localhost:1420"),
                    HeaderValue::from_static("http://127.0.0.1:1420"),
                ])
                .allow_methods([Method::GET, Method::POST, Method::PUT])
                .allow_headers([CONTENT_TYPE]),
        )
        .with_state(state)
}

async fn library_status(State(state): State<ApiState>) -> impl IntoResponse {
    match state.active.read() {
        Ok(active) => match active.as_ref() {
            Some(library) => Json(LibraryStatus {
                open: true,
                root: Some(library.root.clone()),
            })
            .into_response(),
            None => match state.saved_root.read() {
                Ok(root) => Json(LibraryStatus {
                    open: false,
                    root: root.clone(),
                })
                .into_response(),
                Err(_) => internal_error("saved library state lock failed"),
            },
        },
        Err(_) => internal_error("library state lock failed"),
    }
}

async fn open_library(
    State(state): State<ApiState>,
    Json(request): Json<OpenLibraryRequest>,
) -> impl IntoResponse {
    let index_path = state.index_path.as_ref().clone();
    let extractor = state.extractor.clone();
    let opened = match tokio::task::spawn_blocking(move || {
        let root = std::fs::canonicalize(&request.path)
            .map_err(|err| format!("cannot open library: {err}"))?;
        if !root.is_dir() {
            return Err("library path is not a directory".to_owned());
        }
        let vault = match extractor {
            Some(extractor) => Vault::open_with_extractor(&root, index_path, extractor),
            None => Vault::open(&root, index_path),
        }
        .map_err(|err| format!("cannot initialize library index: {err}"))?;
        Ok::<_, String>((root, Arc::new(vault)))
    })
    .await
    {
        Ok(Ok(opened)) => opened,
        Ok(Err(error)) if error == "library path is not a directory" => {
            return bad_request(&error);
        }
        Ok(Err(error)) if error.starts_with("cannot open library:") => {
            return bad_request(&error);
        }
        Ok(Err(error)) => return internal_error(&error),
        Err(error) => {
            return internal_error(&format!("library initialization task failed: {error}"));
        }
    };
    let (root, vault) = opened;
    let (watcher, monitor_keepalive) = start_library_monitor(root.clone(), Arc::clone(&vault));
    if let Err(err) = save_library_root(&state.index_path, &root) {
        return internal_error(&format!("cannot save library selection: {err}"));
    }
    match state.saved_root.write() {
        Ok(mut saved_root) => *saved_root = Some(root.clone()),
        Err(_) => return internal_error("saved library state lock failed"),
    }
    match state.active.write() {
        Ok(mut active) => {
            *active = Some(Arc::new(ActiveLibrary {
                root: root.clone(),
                vault,
                _watcher: watcher,
                _monitor_keepalive: monitor_keepalive,
            }));
            Json(LibraryStatus {
                open: true,
                root: Some(root),
            })
            .into_response()
        }
        Err(_) => internal_error("library state lock failed"),
    }
}

async fn list_notes(State(state): State<ApiState>) -> impl IntoResponse {
    let Some(library) = active_library(&state) else {
        return not_found("no library is open");
    };
    match library.vault.list_notes() {
        Ok(notes) => Json(
            notes
                .into_iter()
                .map(|path| NoteSummary { path })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(err) => internal_error(&format!("cannot list notes: {err}")),
    }
}

async fn read_note(State(state): State<ApiState>, Path(path): Path<String>) -> impl IntoResponse {
    let Some(library) = active_library(&state) else {
        return not_found("no library is open");
    };
    match library.vault.read_note(&path) {
        Ok(content) => Json(Note { path, content }).into_response(),
        Err(err) if is_not_found(&*err) => not_found("note not found"),
        Err(err) if is_bad_path(&*err) => bad_request(&err.to_string()),
        Err(err) => internal_error(&format!("cannot read note: {err}")),
    }
}

async fn save_note(
    State(state): State<ApiState>,
    Path(path): Path<String>,
    Json(request): Json<SaveRequest>,
) -> impl IntoResponse {
    let Some(library) = active_library(&state) else {
        return not_found("no library is open");
    };
    match library
        .vault
        .save_note(&path, &request.expected_content, &request.content)
    {
        Ok(SaveOutcome::Saved) => StatusCode::NO_CONTENT.into_response(),
        Ok(SaveOutcome::Conflict { path }) => (
            StatusCode::CONFLICT,
            Json(ConflictResponse {
                error: "note changed; competing content was preserved",
                conflict_file: path,
            }),
        )
            .into_response(),
        Err(err) if is_bad_path(&*err) => bad_request(&err.to_string()),
        Err(err) => internal_error(&format!("cannot save note: {err}")),
    }
}

async fn search_notes(
    State(state): State<ApiState>,
    Query(query): Query<SearchQuery>,
) -> impl IntoResponse {
    let Some(library) = active_library(&state) else {
        return not_found("no library is open");
    };
    // Search refreshes the on-disk index, which can block on cloud/FUSE-backed
    // libraries. Keep that synchronous filesystem work off Tokio's async workers.
    let result = tokio::task::spawn_blocking(move || {
        library.vault.search_filtered(
            &query.q,
            query.folder.as_deref(),
            query.tag.as_deref(),
            query.limit.unwrap_or(50),
        )
    })
    .await;
    match result {
        Ok(Ok(hits)) => Json(
            hits.into_iter()
                .map(|hit| SearchResponseHit {
                    path: hit.path,
                    title: hit.title,
                    snippet: hit.snippet,
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Ok(Err(err)) if is_bad_query(&*err) || is_bad_path(&*err) => {
            bad_request(&format!("invalid search query or filter: {err}"))
        }
        Ok(Err(err)) => internal_error(&format!("search failed: {err}")),
        Err(err) => internal_error(&format!("search task failed: {err}")),
    }
}

fn start_library_monitor(
    root: PathBuf,
    vault: Arc<Vault>,
) -> (Option<RecommendedWatcher>, mpsc::Sender<()>) {
    let (event_tx, event_rx) = mpsc::channel();
    let keepalive = event_tx.clone();
    let watcher = match RecommendedWatcher::new(
        move |_event: notify::Result<notify::Event>| {
            let _ = event_tx.send(());
        },
        notify::Config::default(),
    ) {
        Ok(mut watcher) => match watcher.watch(&root, RecursiveMode::Recursive) {
            Ok(()) => Some(watcher),
            Err(error) => {
                eprintln!(
                    "cannot watch library {}: {error}; using periodic reconciliation",
                    root.display()
                );
                None
            }
        },
        Err(error) => {
            eprintln!(
                "cannot start library watcher {}: {error}; using periodic reconciliation",
                root.display()
            );
            None
        }
    };

    drop(thread::spawn(move || {
        loop {
            match event_rx.recv_timeout(Duration::from_secs(30)) {
                Ok(()) => {
                    // Coalesce editor save bursts and atomic-rename sequences.
                    thread::sleep(Duration::from_millis(250));
                    while event_rx.try_recv().is_ok() {}
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if let Err(error) = vault.refresh_index() {
                eprintln!("cannot refresh library index {}: {error}", root.display());
            }
        }
    }));

    (watcher, keepalive)
}

fn active_library(state: &ApiState) -> Option<Arc<ActiveLibrary>> {
    state.active.read().ok()?.as_ref().cloned()
}

fn is_not_found(err: &(dyn Error + 'static)) -> bool {
    err.downcast_ref::<std::io::Error>()
        .is_some_and(|io_err| io_err.kind() == std::io::ErrorKind::NotFound)
}

fn is_bad_path(err: &(dyn Error + 'static)) -> bool {
    err.downcast_ref::<std::io::Error>().is_some_and(|io_err| {
        matches!(
            io_err.kind(),
            std::io::ErrorKind::InvalidInput | std::io::ErrorKind::PermissionDenied
        )
    })
}

fn is_bad_query(err: &(dyn Error + 'static)) -> bool {
    err.downcast_ref::<rusqlite::Error>().is_some_and(|db_err| {
        matches!(
            db_err,
            rusqlite::Error::SqliteFailure(_, Some(message)) if message.contains("fts5")
        )
    })
}

fn bad_request(message: &str) -> axum::response::Response {
    (
        StatusCode::BAD_REQUEST,
        Json(ApiError {
            error: message.into(),
        }),
    )
        .into_response()
}

fn not_found(message: &str) -> axum::response::Response {
    (
        StatusCode::NOT_FOUND,
        Json(ApiError {
            error: message.into(),
        }),
    )
        .into_response()
}

fn internal_error(message: &str) -> axum::response::Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError {
            error: message.into(),
        }),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_starts_without_a_library() {
        let temp = tempfile::tempdir().unwrap();
        let state = ApiState::new(temp.path().join("index.sqlite3"));
        assert!(state.active.read().unwrap().is_none());
    }
}
