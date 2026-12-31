//! Content sent by AI apps waits here as files until the user reviews it.
//!
//! The MCP helper (see `mcp.rs`) runs as a separate process, so files are the
//! hand-off point: the helper never opens the database, and content can arrive
//! while the app is closed. Only `accept` saves anything for real.

use std::fs;
use std::path::{Path, PathBuf};

use rand::Rng;
use rusqlite::{Connection, Transaction};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// Must match `identifier` in tauri.conf.json, which Tauri uses for its data folder.
const APP_IDENTIFIER: &str = "com.flashcode.app";

/// A kind of content that can wait for review. Each kind has its own folder.
pub trait InboxItem: Serialize + DeserializeOwned {
    const FOLDER: &'static str;

    /// Returns every problem at once, so an AI app can fix them all in one retry.
    fn validate(&self) -> Result<(), Vec<String>>;
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft<T> {
    pub id: String,
    pub received_at: String,
    /// v0.3.6 stored quizzes under `quiz`.
    #[serde(alias = "quiz")]
    pub content: T,
}

/// The same folder in the app and in the helper, which has no Tauri app handle.
pub fn root() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|dir| dir.join(APP_IDENTIFIER))
        .ok_or_else(|| "Could not find the application data folder".to_string())
}

/// Draft IDs become file names, so anything that could leave the inbox is refused.
fn draft_path<T: InboxItem>(root: &Path, id: &str) -> Result<PathBuf, String> {
    let is_safe = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !is_safe {
        return Err("Invalid draft ID".to_string());
    }
    Ok(root.join(T::FOLDER).join(format!("{id}.json")))
}

fn write_draft<T: InboxItem>(root: &Path, draft: &Draft<T>) -> Result<(), String> {
    let path = draft_path::<T>(root, &draft.id)?;
    let json = serde_json::to_vec_pretty(draft).map_err(|e| format!("Failed to encode draft: {e}"))?;

    // Write then rename, so the app never reads a half-written draft.
    let temp_path = path.with_extension("tmp");
    fs::write(&temp_path, json).map_err(|e| format!("Failed to save to the inbox: {e}"))?;
    fs::rename(&temp_path, &path).map_err(|e| format!("Failed to save to the inbox: {e}"))
}

fn read_draft<T: InboxItem>(path: &Path) -> Result<Draft<T>, String> {
    let json = fs::read(path).map_err(|e| format!("Failed to read draft: {e}"))?;
    let draft: Draft<T> =
        serde_json::from_slice(&json).map_err(|e| format!("Draft is not valid: {e}"))?;
    draft.content.validate().map_err(|problems| problems.join(" "))?;
    Ok(draft)
}

pub fn add<T: InboxItem>(root: &Path, content: T) -> Result<Draft<T>, String> {
    content.validate().map_err(|problems| problems.join(" "))?;
    fs::create_dir_all(root.join(T::FOLDER))
        .map_err(|e| format!("Failed to create the inbox: {e}"))?;

    let now = chrono::Utc::now();
    let draft = Draft {
        id: format!("{}-{:08x}", now.timestamp_millis(), rand::thread_rng().gen::<u32>()),
        received_at: now.to_rfc3339(),
        content,
    };
    write_draft(root, &draft)?;
    Ok(draft)
}

/// Oldest first. Unreadable files are skipped so one bad draft cannot hide the rest.
pub fn list<T: InboxItem>(root: &Path) -> Result<Vec<Draft<T>>, String> {
    let dir = root.join(T::FOLDER);
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to open the inbox: {e}"))?;
    let mut drafts: Vec<Draft<T>> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| match read_draft(&path) {
            Ok(draft) => Some(draft),
            Err(e) => {
                eprintln!("Skipping draft {}: {e}", path.display());
                None
            }
        })
        .collect();
    drafts.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(drafts)
}

pub fn remove<T: InboxItem>(root: &Path, id: &str) -> Result<(), String> {
    fs::remove_file(draft_path::<T>(root, id)?).map_err(|e| format!("Failed to remove draft: {e}"))
}

/// Runs `save` and removes the draft from the inbox, or does neither.
pub fn accept<T: InboxItem, R>(
    root: &Path,
    id: &str,
    conn: &Connection,
    save: impl FnOnce(&Transaction, &T) -> Result<R, String>,
) -> Result<R, String> {
    let draft: Draft<T> = read_draft(&draft_path::<T>(root, id)?)?;

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("Failed to start saving: {e}"))?;
    let saved = save(&tx, &draft.content)?;

    // Removing first means a failure here rolls the save back instead of duplicating it.
    remove::<T>(root, id)?;
    if let Err(e) = tx.commit() {
        write_draft(root, &draft)?;
        return Err(format!("Failed to save: {e}"));
    }
    Ok(saved)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) struct TempInbox(pub PathBuf);

    impl TempInbox {
        pub(crate) fn new() -> Self {
            Self(std::env::temp_dir().join(format!(
                "flashcode_inbox_test_{:016x}",
                rand::thread_rng().gen::<u64>()
            )))
        }
    }

    impl Drop for TempInbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Serialize, Deserialize)]
    struct Note(String);

    impl InboxItem for Note {
        const FOLDER: &'static str = "note-inbox";

        fn validate(&self) -> Result<(), Vec<String>> {
            if self.0.is_empty() { Err(vec!["Empty".into()]) } else { Ok(()) }
        }
    }

    #[test]
    fn identifier_matches_tauri_config() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], APP_IDENTIFIER);
    }

    #[test]
    fn skips_bad_files_and_refuses_unsafe_ids() {
        let inbox = TempInbox::new();
        assert!(list::<Note>(&inbox.0).unwrap().is_empty());
        assert!(add(&inbox.0, Note(String::new())).is_err());
        add(&inbox.0, Note("hello".into())).unwrap();
        let folder = inbox.0.join(Note::FOLDER);
        fs::write(folder.join("broken.json"), "{").unwrap();
        fs::write(folder.join("notes.txt"), "hello").unwrap();

        assert_eq!(list::<Note>(&inbox.0).unwrap().len(), 1);
        for id in ["", "../secret", "a/b", "a.b", "a\\b"] {
            assert!(remove::<Note>(&inbox.0, id).is_err());
        }
    }

    #[test]
    fn reads_drafts_saved_by_the_first_version() {
        let inbox = TempInbox::new();
        let folder = inbox.0.join(Note::FOLDER);
        fs::create_dir_all(&folder).unwrap();
        let old = json!({ "id": "1-a", "receivedAt": "2026-12-31T08:03:38Z", "quiz": "hello" });
        fs::write(folder.join("1-a.json"), old.to_string()).unwrap();
        assert_eq!(list::<Note>(&inbox.0).unwrap()[0].content.0, "hello");
    }
}
