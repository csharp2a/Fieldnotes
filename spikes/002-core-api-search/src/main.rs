use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path as FsPath, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
struct AppState {
    root: Arc<PathBuf>,
    db: Arc<Mutex<Connection>>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

#[derive(Deserialize)]
struct WriteNote {
    content: String,
    expected_content: Option<String>,
}

#[derive(Serialize)]
struct Note {
    path: String,
    content: String,
}

#[derive(Serialize, Deserialize)]
struct SearchHit {
    path: String,
    title: String,
    snippet: String,
}

#[derive(Serialize)]
struct Conflict {
    error: &'static str,
    conflict_file: String,
}

fn make_state(
    root: PathBuf,
    db_path: &FsPath,
) -> Result<AppState, Box<dyn std::error::Error + Send + Sync>> {
    fs::create_dir_all(&root)?;
    let db = Connection::open(db_path)?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS note_fts USING fts5(
            path UNINDEXED, title, body, tokenize='unicode61'
        );",
    )?;
    Ok(AppState {
        root: Arc::new(root),
        db: Arc::new(Mutex::new(db)),
    })
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/search", get(search))
        .route("/api/notes/{*path}", get(read_note).put(write_note))
        .with_state(state)
}

fn safe_path(root: &FsPath, rel: &str) -> Option<PathBuf> {
    let path = FsPath::new(rel);
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return None;
    }
    Some(root.join(path))
}

fn reindex(state: &AppState) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut files = Vec::new();
    collect_markdown(&state.root, &state.root, &mut files)?;
    let db = state.db.lock().map_err(|_| "index lock poisoned")?;
    db.execute("DELETE FROM note_fts", [])?;
    for path in files {
        let content = fs::read_to_string(&path)?;
        let relative = path
            .strip_prefix(&*state.root)?
            .to_string_lossy()
            .replace('\\', "/");
        let title = path.file_stem().unwrap_or_default().to_string_lossy();
        db.execute(
            "INSERT INTO note_fts(path, title, body) VALUES (?1, ?2, ?3)",
            params![relative, title.as_ref(), content],
        )?;
    }
    Ok(())
}

fn collect_markdown(
    root: &FsPath,
    dir: &FsPath,
    output: &mut Vec<PathBuf>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            collect_markdown(root, &entry.path(), output)?;
        } else if ty.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        {
            output.push(entry.path());
        }
    }
    output.sort_by_key(|path| path.strip_prefix(root).unwrap_or(path).to_path_buf());
    Ok(())
}

async fn read_note(State(state): State<AppState>, Path(rel): Path<String>) -> impl IntoResponse {
    let Some(path) = safe_path(&state.root, &rel) else {
        return (StatusCode::BAD_REQUEST, "invalid note path").into_response();
    };
    match fs::read_to_string(path) {
        Ok(content) => Json(Note { path: rel, content }).into_response(),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            (StatusCode::NOT_FOUND, "note not found").into_response()
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "read failed").into_response(),
    }
}

async fn write_note(
    State(state): State<AppState>,
    Path(rel): Path<String>,
    Json(request): Json<WriteNote>,
) -> impl IntoResponse {
    let Some(path) = safe_path(&state.root, &rel) else {
        return (StatusCode::BAD_REQUEST, "invalid note path").into_response();
    };
    let current = fs::read_to_string(&path).ok();
    if let (Some(expected), Some(actual)) =
        (request.expected_content.as_deref(), current.as_deref())
        && expected != actual
    {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        let conflict_name = if extension.is_empty() {
            format!("{stem}.conflict-{stamp}.md")
        } else {
            format!("{stem}.conflict-{stamp}.{extension}")
        };
        let conflict_path = path.with_file_name(conflict_name);
        if let Some(parent) = conflict_path.parent()
            && fs::create_dir_all(parent).is_err()
        {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "conflict directory failed",
            )
                .into_response();
        }
        if fs::write(&conflict_path, request.content).is_err() {
            return (StatusCode::INTERNAL_SERVER_ERROR, "conflict copy failed").into_response();
        }
        let conflict_rel = conflict_path
            .strip_prefix(&*state.root)
            .unwrap_or(&conflict_path)
            .to_string_lossy()
            .replace('\\', "/");
        return (
            StatusCode::CONFLICT,
            Json(Conflict {
                error: "note changed since it was read; competing content preserved",
                conflict_file: conflict_rel,
            }),
        )
            .into_response();
    }
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_err()
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, "note directory failed").into_response();
    }
    if fs::write(path, request.content).is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "write failed").into_response();
    }
    if reindex(&state).is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "index update failed").into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> impl IntoResponse {
    if query.q.trim().is_empty() {
        return Json(Vec::<SearchHit>::new()).into_response();
    }
    if reindex(&state).is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "index refresh failed").into_response();
    }
    let db = match state.db.lock() {
        Ok(db) => db,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "index lock failed").into_response(),
    };
    let mut statement = match db.prepare(
        "SELECT path, title, snippet(note_fts, 2, '<b>', '</b>', '…', 18)
         FROM note_fts WHERE note_fts MATCH ?1 ORDER BY rank LIMIT 20",
    ) {
        Ok(statement) => statement,
        Err(_) => return (StatusCode::BAD_REQUEST, "invalid search query").into_response(),
    };
    let rows = match statement.query_map([query.q], |row| {
        Ok(SearchHit {
            path: row.get(0)?,
            title: row.get(1)?,
            snippet: row.get(2)?,
        })
    }) {
        Ok(rows) => rows,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "search failed").into_response(),
    };
    let hits: Result<Vec<_>, _> = rows.collect();
    match hits {
        Ok(hits) => Json(hits).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "search result failed").into_response(),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let root = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "./sample-vault".to_string());
    let db_path = std::env::var_os("NOTES_INDEX_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("./notes-spike-index.sqlite3"));
    let state = make_state(PathBuf::from(root), &db_path)?;
    reindex(&state)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8765").await?;
    println!("notes spike API on http://127.0.0.1:8765");
    axum::serve(listener, router(state)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use serde_json::Value;
    use tower::ServiceExt;

    fn test_app(root: &FsPath) -> Router {
        let db_path = root.join("index.sqlite3");
        let state = make_state(root.join("vault"), &db_path).unwrap();
        router(state)
    }

    #[tokio::test]
    async fn search_reindexes_external_edits_and_returns_snippets() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("vault");
        fs::create_dir_all(&vault).unwrap();
        fs::write(
            vault.join("Radio.md"),
            "Antenna analyzer notes and measurements",
        )
        .unwrap();
        let app = test_app(temp.path());

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/search?q=analyzer")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let hits: Vec<SearchHit> = serde_json::from_slice(&body).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Radio");
        assert!(hits[0].snippet.contains("<b>analyzer</b>"));

        fs::write(vault.join("Radio.md"), "New content contains balun details").unwrap();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/search?q=balun")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let hits: Vec<SearchHit> = serde_json::from_slice(&body).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Radio");
    }

    #[tokio::test]
    async fn overlapping_write_preserves_competing_version() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("vault");
        fs::create_dir_all(&vault).unwrap();
        fs::write(vault.join("note.md"), "external edit").unwrap();
        let app = test_app(temp.path());
        let payload = serde_json::json!({
            "content": "my competing edit",
            "expected_content": "old base"
        });
        let response = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/notes/note.md")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let details: Value = serde_json::from_slice(&body).unwrap();
        let conflict_file = details["conflict_file"].as_str().unwrap();
        assert!(conflict_file.starts_with("note.conflict-"));
        assert_eq!(
            fs::read_to_string(vault.join(conflict_file)).unwrap(),
            "my competing edit"
        );
        assert_eq!(
            fs::read_to_string(vault.join("note.md")).unwrap(),
            "external edit"
        );
    }

    #[tokio::test]
    async fn rejects_path_traversal() {
        let temp = tempfile::tempdir().unwrap();
        let app = test_app(temp.path());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/notes/%2E%2E/secrets.md")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::OK);
    }
}
