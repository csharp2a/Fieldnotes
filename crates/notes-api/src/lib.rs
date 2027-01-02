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
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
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
    ocr_enabled: Arc<AtomicBool>,
    index_generation: Arc<AtomicU64>,
    background_index_lock: Arc<Mutex<()>>,
    active: Arc<RwLock<Option<Arc<ActiveLibrary>>>>,
    saved_root: Arc<RwLock<Option<PathBuf>>>,
}

struct ActiveLibrary {
    root: PathBuf,
    vault: Arc<Vault>,
    generation: Arc<AtomicU64>,
    _watcher: Option<RecommendedWatcher>,
    _monitor_keepalive: mpsc::Sender<()>,
}

#[derive(Deserialize)]
struct OpenLibraryRequest {
    path: PathBuf,
}

#[derive(Deserialize)]
struct OcrSettingsRequest {
    enabled: bool,
}

#[derive(Serialize)]
struct OcrSettingsStatus {
    enabled: bool,
    available: bool,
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
            ocr_enabled: Arc::new(AtomicBool::new(false)),
            index_generation: Arc::new(AtomicU64::new(0)),
            background_index_lock: Arc::new(Mutex::new(())),
            active: Arc::new(RwLock::new(None)),
            saved_root: Arc::new(RwLock::new(saved_root)),
        }
    }
}

fn index_path_for_library(index_path: &FsPath, root: &FsPath) -> PathBuf {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    root.to_string_lossy().hash(&mut hasher);
    let file_stem = index_path
        .file_stem()
        .unwrap_or_else(|| std::ffi::OsStr::new("index"))
        .to_string_lossy();
    let extension = index_path
        .extension()
        .unwrap_or_else(|| std::ffi::OsStr::new("sqlite3"))
        .to_string_lossy();
    index_path.with_file_name(format!("{file_stem}-{:016x}.{extension}", hasher.finish()))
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
        .route("/api/settings/ocr", post(set_ocr_enabled))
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
    let extractor = if state.ocr_enabled.load(Ordering::Relaxed) {
        state.extractor.clone()
    } else {
        None
    };
    let opened = match tokio::task::spawn_blocking(move || {
        let root = std::fs::canonicalize(&request.path)
            .map_err(|err| format!("cannot open library: {err}"))?;
        if !root.is_dir() {
            return Err("library path is not a directory".to_owned());
        }
        let library_index_path = index_path_for_library(&index_path, &root);
        let vault = match extractor {
            Some(extractor) => {
                Vault::open_with_extractor_deferred(&root, library_index_path, extractor)
            }
            None => Vault::open_deferred(&root, library_index_path),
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
    if let Err(err) = save_library_root(&state.index_path, &root) {
        return internal_error(&format!("cannot save library selection: {err}"));
    }
    match state.saved_root.write() {
        Ok(mut saved_root) => *saved_root = Some(root.clone()),
        Err(_) => return internal_error("saved library state lock failed"),
    }
    let activation_state = state.clone();
    let activation_root = root.clone();
    let activation_vault = Arc::clone(&vault);
    let generation = match tokio::task::spawn_blocking(move || {
        activate_library(&activation_state, activation_root, activation_vault)
    })
    .await
    {
        Ok(Ok(generation)) => generation,
        Ok(Err(error)) => return internal_error(&format!("cannot activate library: {error}")),
        Err(error) => {
            return internal_error(&format!("library activation task failed: {error}"));
        }
    };
    schedule_index_refresh(&state, vault, root.clone(), generation);
    Json(LibraryStatus {
        open: true,
        root: Some(root),
    })
    .into_response()
}

fn activate_library(
    state: &ApiState,
    root: PathBuf,
    vault: Arc<Vault>,
) -> Result<u64, Box<dyn Error + Send + Sync>> {
    let mut active = state
        .active
        .write()
        .map_err(|_| std::io::Error::other("library state lock failed"))?;
    let extractor = if state.ocr_enabled.load(Ordering::Acquire) {
        state.extractor.clone()
    } else {
        None
    };
    vault.set_attachment_extractor(extractor)?;
    let generation = state.index_generation.fetch_add(1, Ordering::AcqRel) + 1;
    let library_generation = Arc::new(AtomicU64::new(generation));
    let (watcher, monitor_keepalive) = start_library_monitor(
        root.clone(),
        Arc::clone(&vault),
        Arc::clone(&library_generation),
        Arc::clone(&state.index_generation),
        Arc::clone(&state.background_index_lock),
    );
    *active = Some(Arc::new(ActiveLibrary {
        root,
        vault,
        generation: library_generation,
        _watcher: watcher,
        _monitor_keepalive: monitor_keepalive,
    }));
    Ok(generation)
}

async fn set_ocr_enabled(
    State(state): State<ApiState>,
    Json(request): Json<OcrSettingsRequest>,
) -> impl IntoResponse {
    let available = state.extractor.is_some();
    let enabled = request.enabled && available;
    let setting_state = state.clone();
    let setting_result = tokio::task::spawn_blocking(move || -> Result<_, String> {
        let _background_index = setting_state
            .background_index_lock
            .lock()
            .map_err(|_| "background index lock poisoned".to_owned())?;
        setting_state.ocr_enabled.store(enabled, Ordering::Release);
        let refresh = {
            let active = setting_state
                .active
                .write()
                .map_err(|_| "library state lock failed".to_owned())?;
            if let Some(library) = active.as_ref() {
                let extractor = enabled.then(|| setting_state.extractor.clone()).flatten();
                library
                    .vault
                    .set_attachment_extractor(extractor)
                    .map_err(|error| format!("cannot update OCR setting: {error}"))?;
                let generation = setting_state
                    .index_generation
                    .fetch_add(1, Ordering::AcqRel)
                    + 1;
                library.generation.store(generation, Ordering::Release);
                Some((Arc::clone(&library.vault), library.root.clone(), generation))
            } else {
                None
            }
        };
        if !enabled {
            if let Some((vault, _, _)) = &refresh {
                vault
                    .set_attachment_extractor(None)
                    .and_then(|()| vault.clear_attachment_ocr_cache())
                    .and_then(|()| vault.refresh_index())
                    .map_err(|error| format!("cannot clear disabled OCR index: {error}"))?;
            }
        }
        Ok(refresh)
    })
    .await;
    let refresh = match setting_result {
        Ok(Ok(refresh)) => refresh,
        Ok(Err(error)) => return internal_error(&error),
        Err(error) => return internal_error(&format!("OCR setting task failed: {error}")),
    };
    if enabled {
        if let Some((vault, root, generation)) = refresh {
            schedule_index_refresh(&state, vault, root, generation);
        }
    }
    Json(OcrSettingsStatus { enabled, available }).into_response()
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
    let operation_lock = Arc::clone(&state.background_index_lock);
    let current_generation = Arc::clone(&state.index_generation);
    let result = tokio::task::spawn_blocking(move || {
        with_current_library(
            &library,
            &current_generation,
            &operation_lock,
            false,
            || {
                library
                    .vault
                    .save_note(&path, &request.expected_content, &request.content)
            },
        )
    })
    .await;
    match result {
        Ok(Ok(Some(SaveOutcome::Saved))) => StatusCode::NO_CONTENT.into_response(),
        Ok(Ok(Some(SaveOutcome::Conflict { path }))) => (
            StatusCode::CONFLICT,
            Json(ConflictResponse {
                error: "note changed; competing content was preserved",
                conflict_file: path,
            }),
        )
            .into_response(),
        Ok(Ok(None)) => not_found("library changed while the save was pending"),
        Ok(Err(err)) if is_bad_path(&*err) => bad_request(&err.to_string()),
        Ok(Err(err)) => internal_error(&format!("cannot save note: {err}")),
        Err(err) => internal_error(&format!("save task failed: {err}")),
    }
}

async fn search_notes(
    State(state): State<ApiState>,
    Query(query): Query<SearchQuery>,
) -> impl IntoResponse {
    let Some(library) = active_library(&state) else {
        return not_found("no library is open");
    };
    let operation_lock = Arc::clone(&state.background_index_lock);
    let current_generation = Arc::clone(&state.index_generation);
    let result = tokio::task::spawn_blocking(move || {
        with_current_library(&library, &current_generation, &operation_lock, true, || {
            library.vault.search_filtered(
                &query.q,
                query.folder.as_deref(),
                query.tag.as_deref(),
                query.limit.unwrap_or(50),
            )
        })
    })
    .await;
    match result {
        Ok(Ok(Some(hits))) => Json(
            hits.into_iter()
                .map(|hit| SearchResponseHit {
                    path: hit.path,
                    title: hit.title,
                    snippet: hit.snippet,
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Ok(Ok(None)) => not_found("library changed while the search was pending"),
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
    library_generation: Arc<AtomicU64>,
    current_generation: Arc<AtomicU64>,
    background_index_lock: Arc<Mutex<()>>,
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
            let generation = library_generation.load(Ordering::Acquire);
            if let Err(error) = refresh_index_if_current(
                &vault,
                generation,
                &current_generation,
                &background_index_lock,
            ) {
                eprintln!("cannot refresh library index {}: {error}", root.display());
            }
        }
    }));

    (watcher, keepalive)
}

fn schedule_index_refresh(state: &ApiState, vault: Arc<Vault>, root: PathBuf, generation: u64) {
    let current_generation = Arc::clone(&state.index_generation);
    let background_index_lock = Arc::clone(&state.background_index_lock);
    tokio::task::spawn_blocking(move || {
        if let Err(error) = refresh_index_if_current(
            &vault,
            generation,
            &current_generation,
            &background_index_lock,
        ) {
            eprintln!("cannot refresh library index {}: {error}", root.display());
        }
    });
}

fn refresh_index_if_current(
    vault: &Vault,
    generation: u64,
    current_generation: &AtomicU64,
    background_index_lock: &Mutex<()>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let _background_index = background_index_lock
        .lock()
        .map_err(|_| std::io::Error::other("background index lock poisoned"))?;
    if current_generation.load(Ordering::Acquire) != generation {
        return Ok(());
    }
    vault.refresh_index()
}

fn with_current_library<T>(
    library: &ActiveLibrary,
    current_generation: &AtomicU64,
    background_index_lock: &Mutex<()>,
    validate_after: bool,
    operation: impl FnOnce() -> Result<T, Box<dyn Error + Send + Sync>>,
) -> Result<Option<T>, Box<dyn Error + Send + Sync>> {
    let _background_index = background_index_lock
        .lock()
        .map_err(|_| std::io::Error::other("background index lock poisoned"))?;
    if library.generation.load(Ordering::Acquire) != current_generation.load(Ordering::Acquire) {
        return Ok(None);
    }
    let result = operation()?;
    if validate_after
        && library.generation.load(Ordering::Acquire) != current_generation.load(Ordering::Acquire)
    {
        return Ok(None);
    }
    Ok(Some(result))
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

    struct FixedExtractor;

    impl notes_core::AttachmentTextExtractor for FixedExtractor {
        fn extract_text(&self, _path: &FsPath) -> Result<String, Box<dyn Error + Send + Sync>> {
            Ok("activationocrmarker".to_owned())
        }
    }

    #[test]
    fn library_activation_applies_the_latest_ocr_setting() {
        let temp = tempfile::tempdir().unwrap();
        let first_root = temp.path().join("first-library");
        let second_root = temp.path().join("second-library");
        std::fs::create_dir_all(&first_root).unwrap();
        std::fs::create_dir_all(&second_root).unwrap();
        std::fs::write(first_root.join("scan.pdf"), b"fixture").unwrap();
        std::fs::write(second_root.join("scan.pdf"), b"fixture").unwrap();
        let index_path = temp.path().join("state/index.sqlite3");
        let extractor: Arc<dyn notes_core::AttachmentTextExtractor> = Arc::new(FixedExtractor);
        let state = ApiState::with_attachment_extractor(index_path.clone(), Arc::clone(&extractor));

        state.ocr_enabled.store(true, Ordering::Release);
        let first_vault = Arc::new(
            Vault::open_deferred(
                &first_root,
                index_path_for_library(&index_path, &first_root),
            )
            .unwrap(),
        );
        activate_library(&state, first_root, Arc::clone(&first_vault)).unwrap();
        first_vault.refresh_index().unwrap();
        assert_eq!(first_vault.search("activationocrmarker").unwrap().len(), 1);

        state.ocr_enabled.store(false, Ordering::Release);
        let second_vault = Arc::new(
            Vault::open_with_extractor_deferred(
                &second_root,
                index_path_for_library(&index_path, &second_root),
                Arc::clone(&extractor),
            )
            .unwrap(),
        );
        activate_library(&state, second_root, Arc::clone(&second_vault)).unwrap();
        second_vault.refresh_index().unwrap();
        assert!(
            second_vault
                .search("activationocrmarker")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn library_switch_during_search_discards_stale_results() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("library");
        std::fs::create_dir_all(&root).unwrap();
        let index_path = temp.path().join("state/index.sqlite3");
        let state = ApiState::new(index_path.clone());
        let vault = Arc::new(
            Vault::open_deferred(&root, index_path_for_library(&index_path, &root)).unwrap(),
        );
        activate_library(&state, root, vault).unwrap();
        let library = active_library(&state).unwrap();
        let result = with_current_library(
            &library,
            &state.index_generation,
            &state.background_index_lock,
            true,
            || {
                state.index_generation.fetch_add(1, Ordering::AcqRel);
                Ok("stale search results")
            },
        )
        .unwrap();

        assert_eq!(result, None);
    }

    #[test]
    fn library_switch_during_save_keeps_save_successful() {
        let temp = tempfile::tempdir().unwrap();
        let first_root = temp.path().join("first-library");
        let second_root = temp.path().join("second-library");
        std::fs::create_dir_all(&first_root).unwrap();
        std::fs::create_dir_all(&second_root).unwrap();
        let index_path = temp.path().join("state/index.sqlite3");
        let state = ApiState::new(index_path.clone());
        let first_vault = Arc::new(
            Vault::open_deferred(
                &first_root,
                index_path_for_library(&index_path, &first_root),
            )
            .unwrap(),
        );
        activate_library(&state, first_root, Arc::clone(&first_vault)).unwrap();
        let library = active_library(&state).unwrap();
        let current_generation = Arc::clone(&state.index_generation);
        let operation_lock = Arc::clone(&state.background_index_lock);
        let (operation_started_tx, operation_started_rx) = mpsc::channel();
        let (finish_operation_tx, finish_operation_rx) = mpsc::channel();
        let (activation_started_tx, activation_started_rx) = mpsc::channel();
        let (activation_done_tx, activation_done_rx) = mpsc::channel();

        let operation_thread = thread::spawn(move || {
            with_current_library(
                &library,
                &current_generation,
                &operation_lock,
                false,
                || {
                    operation_started_tx.send(()).unwrap();
                    finish_operation_rx.recv().unwrap();
                    Ok("save completed")
                },
            )
        });
        operation_started_rx.recv().unwrap();

        let activation_state = state.clone();
        let second_vault = Arc::new(
            Vault::open_deferred(
                &second_root,
                index_path_for_library(&index_path, &second_root),
            )
            .unwrap(),
        );
        let activation_thread = thread::spawn(move || {
            activation_started_tx.send(()).unwrap();
            activate_library(&activation_state, second_root, second_vault).unwrap();
            activation_done_tx.send(()).unwrap();
        });

        activation_started_rx.recv().unwrap();
        activation_done_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        finish_operation_tx.send(()).unwrap();
        assert_eq!(
            operation_thread.join().unwrap().unwrap(),
            Some("save completed")
        );
        activation_thread.join().unwrap();
    }

    #[test]
    fn state_starts_without_a_library() {
        let temp = tempfile::tempdir().unwrap();
        let state = ApiState::new(temp.path().join("index.sqlite3"));
        assert!(state.active.read().unwrap().is_none());
    }
}
