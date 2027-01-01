use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use rusqlite::Connection;
use serde_json::Value;
use std::fs;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tower::ServiceExt;

struct BlockingExtractor {
    started: mpsc::Sender<()>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl notes_core::AttachmentTextExtractor for BlockingExtractor {
    fn extract_text(
        &self,
        _path: &std::path::Path,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let _ = self.started.send(());
        self.release
            .lock()
            .unwrap()
            .recv()
            .map_err(|error| Box::<dyn std::error::Error + Send + Sync>::from(error))?;
        Ok("ocralphacompletemarker".to_owned())
    }
}

#[tokio::test]
async fn switching_libraries_during_initial_ocr_leaves_the_active_library_indexed() {
    let temp = tempfile::tempdir().unwrap();
    let first_library = temp.path().join("first-library");
    let second_library = temp.path().join("second-library");
    fs::create_dir_all(&first_library).unwrap();
    fs::create_dir_all(&second_library).unwrap();
    fs::write(first_library.join("scan.pdf"), b"fixture").unwrap();
    fs::write(
        second_library.join("active.md"),
        "secondlibraryactiveindexmarker",
    )
    .unwrap();

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let index_path = temp.path().join("state/index.sqlite3");
    let app = router(ApiState::with_attachment_extractor(
        index_path.clone(),
        Arc::new(BlockingExtractor {
            started: started_tx,
            release: Mutex::new(release_rx),
        }),
    ));
    let enabled = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/settings/ocr")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enabled.status(), StatusCode::OK);

    let first_open_app = app.clone();
    let first_open_path = first_library.clone();
    let first_open = tokio::spawn(async move {
        first_open_app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/library/open")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({"path": first_open_path}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap()
    });
    tokio::task::spawn_blocking(move || started_rx.recv_timeout(Duration::from_secs(5)))
        .await
        .unwrap()
        .expect("first library indexing should reach the blocking extractor");
    assert_eq!(first_open.await.unwrap().status(), StatusCode::OK);

    let second_open = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/library/open")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"path": second_library}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second_open.status(), StatusCode::OK);

    // Give the second, fast Markdown-only scan a chance to finish while the
    // first library's OCR scan is still held at the extractor.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _ = release_tx.send(());

    let index_directory = temp.path().join("state");
    let indexed_active_library = tokio::time::timeout(Duration::from_secs(5), async move {
        loop {
            let directory = index_directory.clone();
            let indexed = tokio::task::spawn_blocking(move || {
                fs::read_dir(directory)
                    .unwrap()
                    .flatten()
                    .filter(|entry| {
                        entry.file_name().to_string_lossy().starts_with("index-")
                            && entry
                                .path()
                                .extension()
                                .is_some_and(|extension| extension == "sqlite3")
                    })
                    .any(|entry| {
                        Connection::open(entry.path())
                            .and_then(|db| {
                                db.query_row(
                                    "SELECT EXISTS(SELECT 1 FROM note_fts WHERE body LIKE ?1)",
                                    ["%secondlibraryactiveindexmarker%"],
                                    |row| row.get::<_, bool>(0),
                                )
                            })
                            .unwrap_or(false)
                    })
            })
            .await
            .unwrap();
            if indexed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(
        indexed_active_library.is_ok(),
        "the active library should eventually get its own index"
    );
    let index_directory = temp.path().join("state");
    let stale_library_marker_in_active_index = tokio::task::spawn_blocking(move || {
        fs::read_dir(index_directory)
            .unwrap()
            .flatten()
            .filter(|entry| {
                entry.file_name().to_string_lossy().starts_with("index-")
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|extension| extension == "sqlite3")
            })
            .any(|entry| {
                Connection::open(entry.path())
                    .and_then(|db| {
                        let active: bool = db.query_row(
                            "SELECT EXISTS(SELECT 1 FROM note_fts WHERE body LIKE ?1)",
                            ["%secondlibraryactiveindexmarker%"],
                            |row| row.get(0),
                        )?;
                        let stale: bool = db.query_row(
                            "SELECT EXISTS(SELECT 1 FROM note_fts WHERE body LIKE ?1)",
                            ["%ocralphacompletemarker%"],
                            |row| row.get(0),
                        )?;
                        Ok::<_, rusqlite::Error>(active && stale)
                    })
                    .unwrap_or(false)
            })
    })
    .await
    .unwrap();
    assert!(
        !stale_library_marker_in_active_index,
        "a completed scan from the previous library must not replace the active library index"
    );
}

#[tokio::test]
async fn opening_library_returns_while_initial_ocr_is_still_running() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(&library).unwrap();
    fs::write(library.join("ready.md"), "markdown-ready-marker").unwrap();
    fs::write(library.join("scan.pdf"), b"fixture").unwrap();

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let extractor = Arc::new(BlockingExtractor {
        started: started_tx,
        release: Mutex::new(release_rx),
    });
    let index_path = temp.path().join("state/index.sqlite3");
    let app = router(ApiState::with_attachment_extractor(
        index_path.clone(),
        extractor,
    ));
    let enabled = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/settings/ocr")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enabled.status(), StatusCode::OK);
    let open_app = app.clone();
    let open_path = library.clone();
    let opening = tokio::spawn(async move {
        open_app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/library/open")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({"path": open_path}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap()
    });

    tokio::task::spawn_blocking(move || started_rx.recv_timeout(Duration::from_secs(5)))
        .await
        .unwrap()
        .expect("initial indexing should reach the blocking extractor");

    let response = tokio::time::timeout(Duration::from_millis(200), opening).await;
    if response.is_err() {
        let _ = release_tx.send(());
        panic!("opening should not wait for OCR");
    }
    let response = response
        .expect("opening should not wait for OCR")
        .expect("open task should complete");
    assert_eq!(response.status(), StatusCode::OK);

    let listed = tokio::time::timeout(
        Duration::from_millis(200),
        app.clone().oneshot(
            Request::builder()
                .uri("/api/notes")
                .body(Body::empty())
                .unwrap(),
        ),
    )
    .await
    .expect("listing Markdown notes should not wait for OCR")
    .unwrap();
    assert_eq!(listed.status(), StatusCode::OK);
    let notes: Vec<Value> =
        serde_json::from_slice(&to_bytes(listed.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(notes, [serde_json::json!({"path": "ready.md"})]);
    let _ = release_tx.send(());

    let found = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/search?q=ocralphacompletemarker")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(found.status(), StatusCode::OK);
    let hits: Vec<Value> =
        serde_json::from_slice(&to_bytes(found.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(hits.len(), 1, "background OCR should reach search");

    let disabled = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/settings/ocr")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":false}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(disabled.status(), StatusCode::OK);
    let empty = app
        .oneshot(
            Request::builder()
                .uri("/api/search?q=ocralphacompletemarker")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let hits: Vec<Value> =
        serde_json::from_slice(&to_bytes(empty.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert!(hits.is_empty(), "disabled OCR text should leave the index");
}

#[tokio::test]
async fn disabling_ocr_waits_for_in_flight_extraction_to_leave_the_index_clean() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(&library).unwrap();
    fs::write(library.join("scan.pdf"), b"fixture").unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let app = router(ApiState::with_attachment_extractor(
        temp.path().join("state/index.sqlite3"),
        Arc::new(BlockingExtractor {
            started: started_tx,
            release: Mutex::new(release_rx),
        }),
    ));
    let enabled = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/settings/ocr")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enabled.status(), StatusCode::OK);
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
    tokio::task::spawn_blocking(move || started_rx.recv_timeout(Duration::from_secs(5)))
        .await
        .unwrap()
        .expect("initial OCR should be in flight");

    let disable_app = app.clone();
    let mut disabling = tokio::spawn(async move {
        disable_app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/settings/ocr")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"enabled":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap()
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut disabling)
            .await
            .is_err(),
        "disabling OCR must wait until in-flight extraction can be reconciled"
    );
    let _ = release_tx.send(());
    assert_eq!(disabling.await.unwrap().status(), StatusCode::OK);

    let empty = app
        .oneshot(
            Request::builder()
                .uri("/api/search?q=ocralphacompletemarker")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let hits: Vec<Value> =
        serde_json::from_slice(&to_bytes(empty.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert!(
        hits.is_empty(),
        "OCR disabled response must leave no OCR hits"
    );
}

#[tokio::test]
async fn attachment_extraction_is_disabled_until_enabled_in_settings() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    fs::create_dir_all(&library).unwrap();
    fs::write(library.join("scan.pdf"), b"fixture").unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let app = router(ApiState::with_attachment_extractor(
        temp.path().join("state/index.sqlite3"),
        Arc::new(BlockingExtractor {
            started: started_tx,
            release: Mutex::new(release_rx),
        }),
    ));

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
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(matches!(
        started_rx.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));

    let enabled = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/settings/ocr")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enabled.status(), StatusCode::OK);
    let setting: Value =
        serde_json::from_slice(&to_bytes(enabled.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(setting["enabled"], true);

    tokio::task::spawn_blocking(move || started_rx.recv_timeout(Duration::from_secs(5)))
        .await
        .unwrap()
        .expect("enabling attachment indexing should start extraction");
    let _ = release_tx.send(());
}

#[tokio::test]
async fn enabling_ocr_reports_when_resources_are_unavailable() {
    let temp = tempfile::tempdir().unwrap();
    let app = router(ApiState::new(temp.path().join("state/index.sqlite3")));
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/settings/ocr")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let setting: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(setting["available"], false);
    assert_eq!(setting["enabled"], false);
}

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

    let index_file = fs::read_dir(index_path.parent().unwrap())
        .unwrap()
        .flatten()
        .find(|entry| {
            entry.file_name().to_string_lossy().starts_with("index-")
                && entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "sqlite3")
        })
        .unwrap();
    let index = Connection::open(index_file.path()).unwrap();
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
