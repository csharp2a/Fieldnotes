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
