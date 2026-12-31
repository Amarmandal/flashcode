//! Quizzes from AI apps, waiting in the inbox for review.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;

use crate::commands::CreateQuizPayload;
use crate::inbox::{self, too_long, InboxItem, MAX_LONG_TEXT, MAX_NAME, MAX_SHORT_TEXT};
use crate::models::QuizWithQuestions;

pub const MAX_QUESTIONS: usize = 200;
pub const MIN_OPTIONS: usize = 2;
pub const MAX_OPTIONS: usize = 6;

impl InboxItem for CreateQuizPayload {
    const FOLDER: &'static str = "quiz-inbox";

    fn validate(&self) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();

        if self.title.trim().is_empty() {
            problems.push("The quiz needs a title.".to_string());
        }
        problems.extend(too_long("The title", &self.title, MAX_NAME));
        if self.questions.is_empty() {
            problems.push("The quiz needs at least one question.".to_string());
        }
        if self.questions.len() > MAX_QUESTIONS {
            problems.push(format!(
                "The quiz has {} questions; the limit is {}.",
                self.questions.len(),
                MAX_QUESTIONS
            ));
        }

        for (index, question) in self.questions.iter().enumerate() {
            let number = index + 1;

            if question.question_text.trim().is_empty() {
                problems.push(format!("Question {number} has no text."));
            }
            problems.extend(too_long(&format!("Question {number}"), &question.question_text, MAX_LONG_TEXT));
            for (index, option) in question.options.iter().enumerate() {
                let name = format!("Question {number}'s option {}", index + 1);
                problems.extend(too_long(&name, &option.option_text, MAX_SHORT_TEXT));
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
                    "Question {number} has the type \"{other:.40}\"; use \"single-choice\" or \"multiple-choice\"."
                )),
            }
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }
}

pub fn accept(root: &Path, id: &str, conn: &Connection) -> Result<QuizWithQuestions, String> {
    inbox::accept(root, id, conn, |tx, quiz| crate::commands::insert_quiz(tx, quiz))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::tests::TempInbox;
    use serde_json::json;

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
    fn validates_correct_answers_for_each_type() {
        assert!(quiz("single-choice", &[true, false]).validate().is_ok());
        assert!(quiz("single-choice", &[true, true]).validate().is_err());
        assert!(quiz("single-choice", &[false, false]).validate().is_err());
        assert!(quiz("multiple-choice", &[true, true]).validate().is_ok());
        assert!(quiz("multiple-choice", &[false, false]).validate().is_err());
        assert!(quiz("true-false", &[true, false]).validate().is_err());
        assert!(quiz("single-choice", &[true]).validate().is_err());
    }

    #[test]
    fn reports_every_problem_at_once() {
        let mut bad = quiz("single-choice", &[false, false]);
        bad.title = " ".into();
        bad.questions[0].question_text = String::new();
        assert_eq!(bad.validate().unwrap_err().len(), 3);

        let mut long = quiz("single-choice", &[true, false]);
        long.title = "x".repeat(MAX_NAME + 1);
        long.questions[0].question_text = "x".repeat(MAX_LONG_TEXT + 1);
        long.questions[0].options[1].option_text = "x".repeat(MAX_SHORT_TEXT + 1);
        let problems = long.validate().unwrap_err();
        assert_eq!(problems.len(), 3);
        assert_eq!(problems[2], "Question 1's option 2 has 2001 characters; the limit is 2000.");
    }

    #[test]
    fn accepting_saves_the_quiz_and_empties_the_inbox() {
        let inbox = TempInbox::new();
        let conn = database();
        let draft = inbox::add(&inbox.0, quiz("single-choice", &[true, false])).unwrap();
        assert_eq!(inbox::list::<CreateQuizPayload>(&inbox.0).unwrap().len(), 1);

        let saved = accept(&inbox.0, &draft.id, &conn).unwrap();
        assert_eq!(saved.quiz.title, "Rust basics");
        assert_eq!(saved.questions[0].options.len(), 2);
        assert_eq!(quiz_count(&conn), 1);
        assert!(inbox::list::<CreateQuizPayload>(&inbox.0).unwrap().is_empty());
        assert!(accept(&inbox.0, &draft.id, &conn).is_err());
        assert_eq!(quiz_count(&conn), 1);
    }

    #[test]
    fn a_failed_save_leaves_the_draft_and_no_partial_quiz() {
        let inbox = TempInbox::new();
        let conn = database();
        conn.execute_batch("DROP TABLE quiz_options").unwrap();
        let draft = inbox::add(&inbox.0, quiz("single-choice", &[true, false])).unwrap();

        assert!(accept(&inbox.0, &draft.id, &conn).is_err());
        assert_eq!(quiz_count(&conn), 0);
        assert_eq!(inbox::list::<CreateQuizPayload>(&inbox.0).unwrap().len(), 1);
    }
}
