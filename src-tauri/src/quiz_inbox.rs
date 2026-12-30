//! Quizzes sent by AI apps wait here as files until the user reviews them.
//!
//! The MCP helper (see `mcp.rs`) runs as a separate process, so files are the
//! hand-off point: the helper never opens the database, and a quiz can arrive
//! while the app is closed. Only `accept` turns a draft into a real quiz.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::commands::CreateQuizPayload;

/// Must match `identifier` in tauri.conf.json, which Tauri uses for its data folder.
const APP_IDENTIFIER: &str = "com.flashcode.app";

pub const MAX_QUESTIONS: usize = 200;
pub const MIN_OPTIONS: usize = 2;
pub const MAX_OPTIONS: usize = 6;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizDraft {
    pub id: String,
    pub received_at: String,
    pub quiz: CreateQuizPayload,
}

/// The same folder in the app and in the helper, which has no Tauri app handle.
pub fn inbox_dir() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|dir| dir.join(APP_IDENTIFIER).join("quiz-inbox"))
        .ok_or_else(|| "Could not find the application data folder".to_string())
}

/// Returns every problem at once, so an AI app can fix them all in one retry.
pub fn validate_quiz(quiz: &CreateQuizPayload) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();

    if quiz.title.trim().is_empty() {
        problems.push("The quiz needs a title.".to_string());
    }
    if quiz.questions.is_empty() {
        problems.push("The quiz needs at least one question.".to_string());
    }
    if quiz.questions.len() > MAX_QUESTIONS {
        problems.push(format!(
            "The quiz has {} questions; the limit is {}.",
            quiz.questions.len(),
            MAX_QUESTIONS
        ));
    }

    for (index, question) in quiz.questions.iter().enumerate() {
        let number = index + 1;

        if question.question_text.trim().is_empty() {
            problems.push(format!("Question {number} has no text."));
        }
        if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&question.options.len()) {
            problems.push(format!(
                "Question {number} has {} options; it needs {MIN_OPTIONS} to {MAX_OPTIONS}.",
                question.options.len()
            ));
        }
        if question.options.iter().any(|o| o.option_text.trim().is_empty()) {
            problems.push(format!("Question {number} has an option with no text."));
        }

        let mut texts = HashSet::new();
        if !question.options.iter().all(|o| texts.insert(o.option_text.trim())) {
            problems.push(format!("Question {number} repeats the same option."));
        }
        let mut ids = HashSet::new();
        if !question.options.iter().all(|o| ids.insert(o.option_id.as_str())) {
            problems.push(format!("Question {number} repeats an option ID."));
        }

        let correct = question.options.iter().filter(|o| o.is_correct).count();
        match question.question_type.as_str() {
            "single-choice" if correct != 1 => problems.push(format!(
                "Question {number} is single-choice but has {correct} correct options; it needs exactly 1."
            )),
            "multiple-choice" if correct == 0 => {
                problems.push(format!("Question {number} has no correct option."))
            }
            "single-choice" | "multiple-choice" => {}
            other => problems.push(format!(
                "Question {number} has the type \"{other}\"; use \"single-choice\" or \"multiple-choice\"."
            )),
        }
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Draft IDs become file names, so anything that could leave the inbox is refused.
fn draft_path(dir: &Path, id: &str) -> Result<PathBuf, String> {
    let is_safe = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !is_safe {
        return Err("Invalid quiz draft ID".to_string());
    }
    Ok(dir.join(format!("{id}.json")))
}

fn write_draft(dir: &Path, draft: &QuizDraft) -> Result<(), String> {
    let path = draft_path(dir, &draft.id)?;
    let json = serde_json::to_vec_pretty(draft).map_err(|e| format!("Failed to encode quiz: {e}"))?;

    // Write then rename, so the app never reads a half-written draft.
    let temp_path = path.with_extension("tmp");
    fs::write(&temp_path, json).map_err(|e| format!("Failed to save quiz to the inbox: {e}"))?;
    fs::rename(&temp_path, &path).map_err(|e| format!("Failed to save quiz to the inbox: {e}"))
}

fn read_draft(path: &Path) -> Result<QuizDraft, String> {
    let json = fs::read(path).map_err(|e| format!("Failed to read quiz draft: {e}"))?;
    let draft: QuizDraft =
        serde_json::from_slice(&json).map_err(|e| format!("Quiz draft is not valid: {e}"))?;
    validate_quiz(&draft.quiz).map_err(|problems| problems.join(" "))?;
    Ok(draft)
}

pub fn add(dir: &Path, quiz: CreateQuizPayload) -> Result<QuizDraft, String> {
    validate_quiz(&quiz).map_err(|problems| problems.join(" "))?;
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create the quiz inbox: {e}"))?;

    let now = chrono::Utc::now();
    let draft = QuizDraft {
        id: format!("{}-{:08x}", now.timestamp_millis(), rand::thread_rng().gen::<u32>()),
        received_at: now.to_rfc3339(),
        quiz,
    };
    write_draft(dir, &draft)?;
    Ok(draft)
}

/// Oldest first. Unreadable files are skipped so one bad draft cannot hide the rest.
pub fn list(dir: &Path) -> Result<Vec<QuizDraft>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to open the quiz inbox: {e}"))?;
    let mut drafts: Vec<QuizDraft> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| match read_draft(&path) {
            Ok(draft) => Some(draft),
            Err(e) => {
                eprintln!("Skipping quiz draft {}: {e}", path.display());
                None
            }
        })
        .collect();
    drafts.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(drafts)
}

pub fn remove(dir: &Path, id: &str) -> Result<(), String> {
    fs::remove_file(draft_path(dir, id)?).map_err(|e| format!("Failed to remove quiz draft: {e}"))
}

/// Saves a draft as a real quiz and removes it from the inbox, or does neither.
pub fn accept(
    dir: &Path,
    id: &str,
    conn: &rusqlite::Connection,
) -> Result<crate::models::QuizWithQuestions, String> {
    let draft = read_draft(&draft_path(dir, id)?)?;

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("Failed to start saving quiz: {e}"))?;
    let saved = crate::commands::insert_quiz(&tx, &draft.quiz)?;

    // Removing first means a failure here rolls the quiz back instead of duplicating it.
    remove(dir, id)?;
    if let Err(e) = tx.commit() {
        write_draft(dir, &draft)?;
        return Err(format!("Failed to save quiz: {e}"));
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

    fn quiz(question_type: &str, correct: &[bool]) -> CreateQuizPayload {
        let options: Vec<_> = correct
            .iter()
            .enumerate()
            .map(|(i, c)| json!({"optionId": i.to_string(), "optionText": format!("Option {i}"), "isCorrect": c}))
            .collect();
        serde_json::from_value(json!({
            "title": "Rust basics",
            "questions": [{"questionType": question_type, "questionText": "Which?", "options": options}]
        }))
        .unwrap()
    }

    fn database() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../migrations/V7__add_quiz_tables.sql"))
            .unwrap();
        conn
    }

    fn quiz_count(conn: &rusqlite::Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM quizzes", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn identifier_matches_tauri_config() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], APP_IDENTIFIER);
    }

    #[test]
    fn validates_correct_answers_for_each_type() {
        assert!(validate_quiz(&quiz("single-choice", &[true, false])).is_ok());
        assert!(validate_quiz(&quiz("single-choice", &[true, true])).is_err());
        assert!(validate_quiz(&quiz("single-choice", &[false, false])).is_err());
        assert!(validate_quiz(&quiz("multiple-choice", &[true, true])).is_ok());
        assert!(validate_quiz(&quiz("multiple-choice", &[false, false])).is_err());
        assert!(validate_quiz(&quiz("true-false", &[true, false])).is_err());
        assert!(validate_quiz(&quiz("single-choice", &[true])).is_err());
    }

    #[test]
    fn reports_every_problem_at_once() {
        let mut bad = quiz("single-choice", &[false, false]);
        bad.title = " ".into();
        bad.questions[0].question_text = String::new();
        assert_eq!(validate_quiz(&bad).unwrap_err().len(), 3);
    }

    #[test]
    fn accepting_saves_the_quiz_and_empties_the_inbox() {
        let inbox = TempInbox::new();
        let conn = database();
        let draft = add(&inbox.0, quiz("single-choice", &[true, false])).unwrap();
        assert_eq!(list(&inbox.0).unwrap().len(), 1);

        let saved = accept(&inbox.0, &draft.id, &conn).unwrap();
        assert_eq!(saved.quiz.title, "Rust basics");
        assert_eq!(saved.questions[0].options.len(), 2);
        assert_eq!(quiz_count(&conn), 1);
        assert!(list(&inbox.0).unwrap().is_empty());
        assert!(accept(&inbox.0, &draft.id, &conn).is_err());
        assert_eq!(quiz_count(&conn), 1);
    }

    #[test]
    fn a_failed_save_leaves_the_draft_and_no_partial_quiz() {
        let inbox = TempInbox::new();
        let conn = database();
        conn.execute_batch("DROP TABLE quiz_options").unwrap();
        let draft = add(&inbox.0, quiz("single-choice", &[true, false])).unwrap();

        assert!(accept(&inbox.0, &draft.id, &conn).is_err());
        assert_eq!(quiz_count(&conn), 0);
        assert_eq!(list(&inbox.0).unwrap().len(), 1);
    }

    #[test]
    fn skips_bad_files_and_refuses_unsafe_ids() {
        let inbox = TempInbox::new();
        assert!(list(&inbox.0).unwrap().is_empty());
        add(&inbox.0, quiz("single-choice", &[true, false])).unwrap();
        fs::write(inbox.0.join("broken.json"), "{").unwrap();
        fs::write(inbox.0.join("notes.txt"), "hello").unwrap();

        assert_eq!(list(&inbox.0).unwrap().len(), 1);
        for id in ["", "../secret", "a/b", "a.b", "a\\b"] {
            assert!(remove(&inbox.0, id).is_err());
        }
    }
}
