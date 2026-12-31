use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::Value;
use std::fs;
use tower::ServiceExt;

use notes_api::{ApiState, router};

#[tokio::test]
async fn local_api_opens_library_lists_notes_and_searches_markdown() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(&library).unwrap();
    fs::write(
        library.join("Radio.md"),
        "Antenna analyzer Elasticsearch notes",
    )
    .unwrap();
    let app = router(ApiState::new(temp.path().join("state/index.sqlite3")));

    let opened = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(opened.status(), StatusCode::OK);

    let listed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/notes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(listed.status(), StatusCode::OK);
    let notes: Vec<Value> =
        serde_json::from_slice(&to_bytes(listed.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(notes, [serde_json::json!({"path": "Radio.md"})]);

    let found = app
        .oneshot(
            Request::builder()
                .uri("/api/search?q=analyzer")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(found.status(), StatusCode::OK);
    let hits: Vec<Value> =
        serde_json::from_slice(&to_bytes(found.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["title"], "Radio");

    let prefix_match = router(ApiState::new(temp.path().join("state/prefix.sqlite3")));
    let opened = prefix_match
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(opened.status(), StatusCode::OK);
    let found = prefix_match
        .oneshot(
            Request::builder()
                .uri("/api/search?q=elastic")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(found.status(), StatusCode::OK);
    let hits: Vec<Value> =
        serde_json::from_slice(&to_bytes(found.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["title"], "Radio");
}

#[tokio::test]
async fn external_note_changes_are_reindexed_without_a_search_request() {
    use rusqlite::Connection;
    use std::time::{Duration, Instant};

    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(&library).unwrap();
    let note = library.join("Radio.md");
    fs::write(&note, "originalmarker radio notes").unwrap();
    let index_path = temp.path().join("state/index.sqlite3");
    let app = router(ApiState::new(index_path.clone()));
    let opened = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(opened.status(), StatusCode::OK);

    let index = Connection::open(index_path).unwrap();
    fs::write(&note, "externalmarker radio notes").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let count: i64 = index
            .query_row(
                "SELECT count(*) FROM note_fts WHERE note_fts MATCH ?1",
                ["externalmarker"],
                |row| row.get(0),
            )
            .unwrap();
        if count == 1 || Instant::now() >= deadline {
            assert_eq!(
                count, 1,
                "external content should be indexed without a query"
            );
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let old_count: i64 = index
        .query_row(
            "SELECT count(*) FROM note_fts WHERE note_fts MATCH ?1",
            ["originalmarker"],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(old_count, 0);
}

#[tokio::test]
async fn opening_a_nested_library_lists_only_notes_below_that_root() {
    let temp = tempfile::tempdir().unwrap();
    let outer = temp.path().join("OneDrive");
    let selected = outer.join("AI");
    fs::create_dir_all(&selected).unwrap();
    fs::create_dir_all(outer.join("Other")).unwrap();
    fs::write(selected.join("inside.md"), "selected directory").unwrap();
    fs::write(outer.join("outside.md"), "parent directory").unwrap();
    fs::write(outer.join("Other/sibling.md"), "sibling directory").unwrap();
    let app = router(ApiState::new(temp.path().join("state/index.sqlite3")));

    let opened = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"path": selected}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(opened.status(), StatusCode::OK);

    let listed = app
        .oneshot(
            Request::builder()
                .uri("/api/notes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let notes: Vec<Value> =
        serde_json::from_slice(&to_bytes(listed.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(notes, [serde_json::json!({"path": "inside.md"})]);
}

#[tokio::test]
async fn search_filters_results_by_folder_and_frontmatter_tag() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(library.join("Projects")).unwrap();
    fs::create_dir_all(library.join("Archive")).unwrap();
    fs::write(
        library.join("Projects/Field Day.md"),
        "---\ntags: [ham-radio, field-day]\n---\nAntenna setup notes",
    )
    .unwrap();
    fs::write(
        library.join("Projects/Bench.md"),
        "---\ntags: [ham-radio]\n---\nAntenna analyzer notes",
    )
    .unwrap();
    fs::write(
        library.join("Archive/Field Day.md"),
        "---\ntags: [field-day]\n---\nAntenna archive notes",
    )
    .unwrap();
    let app = router(ApiState::new(temp.path().join("state/index.sqlite3")));
    let opened = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(opened.status(), StatusCode::OK);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/search?q=antenna&folder=Projects&tag=field-day")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let hits: Vec<Value> =
        serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["path"], "Projects/Field Day.md");
}

#[tokio::test]
async fn saved_library_is_reported_pending_then_restored_on_request() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(library.join("Projects/Radio")).unwrap();
    fs::write(
        library.join("Projects/Radio/Field day.md"),
        "portable setup",
    )
    .unwrap();
    let index_path = temp.path().join("state/index.sqlite3");
    let app = router(ApiState::new(index_path.clone()));
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let restarted = router(ApiState::new(index_path));
    let status = restarted
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/library")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status.status(), StatusCode::OK);
    let status: Value =
        serde_json::from_slice(&to_bytes(status.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(status["open"], false);
    assert_eq!(
        status["root"],
        serde_json::json!(fs::canonicalize(&library).unwrap())
    );

    let not_open = restarted
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/notes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_open.status(), StatusCode::NOT_FOUND);

    let restored = restarted
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restored.status(), StatusCode::OK);

    let response = restarted
        .oneshot(
            Request::builder()
                .uri("/api/notes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let notes: Vec<Value> =
        serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(
        notes,
        [serde_json::json!({"path": "Projects/Radio/Field day.md"})]
    );
}

#[tokio::test]
async fn api_preserves_conflicting_edit_and_returns_409() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(&library).unwrap();
    let note = library.join("Radio.md");
    fs::write(&note, "base version").unwrap();
    let app = router(ApiState::new(temp.path().join("state/index.sqlite3")));
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"path": library}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    fs::write(&note, "external version").unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/notes/Radio.md")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "expected_content": "base version",
                        "content": "desktop version"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let details: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(fs::read_to_string(note).unwrap(), "external version");
    assert_eq!(
        fs::read_to_string(library.join(details["conflict_file"].as_str().unwrap())).unwrap(),
        "desktop version"
    );
}

#[tokio::test]
async fn api_returns_not_found_until_a_library_is_opened() {
    let temp = tempfile::tempdir().unwrap();
    let app = router(ApiState::new(temp.path().join("state/index.sqlite3")));
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/notes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
