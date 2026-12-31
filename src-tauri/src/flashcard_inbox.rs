//! Flashcards from AI apps, waiting in the inbox for review.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::inbox::{self, InboxItem};
use crate::models::{NormalCard, NormalDeck};

pub const MAX_CARDS: usize = 200;

/// In a draft, the back is the AI app's text. The app turns it into HTML when saving.
#[derive(Debug, Serialize, Deserialize)]
pub struct Flashcard {
    pub front: String,
    pub back: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashcardSet {
    /// Only a suggestion: the helper cannot see the user's decks.
    pub deck_name: String,
    pub cards: Vec<Flashcard>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeckChoice {
    Existing(i64),
    New(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedFlashcards {
    pub deck_name: String,
    pub added: usize,
    /// Cards whose front was already in the deck.
    pub skipped: usize,
}

impl InboxItem for FlashcardSet {
    const FOLDER: &'static str = "flashcard-inbox";

    fn validate(&self) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();

        if self.deck_name.trim().is_empty() {
            problems.push("The cards need a deck name.".to_string());
        }
        if self.cards.is_empty() {
            problems.push("There must be at least one card.".to_string());
        }
        if self.cards.len() > MAX_CARDS {
            problems.push(format!(
                "There are {} cards; the limit is {MAX_CARDS}.",
                self.cards.len()
            ));
        }

        let mut first_use = HashMap::new();
        for (index, card) in self.cards.iter().enumerate() {
            let number = index + 1;
            let front = card.front.trim();
            if front.is_empty() {
                problems.push(format!("Card {number} has no front."));
            } else if let Some(first) = first_use.get(front) {
                problems.push(format!("Card {number} has the same front as card {first}."));
            } else {
                first_use.insert(front, number);
            }
            if card.back.trim().is_empty() {
                problems.push(format!("Card {number} has no back."));
            }
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }
}

fn find_or_create_deck(conn: &Connection, choice: &DeckChoice) -> Result<(i64, String), String> {
    match choice {
        DeckChoice::Existing(id) => conn
            .query_row("SELECT name FROM normal_decks WHERE id = ?1", [id], |row| row.get(0))
            .optional()
            .map_err(|e| format!("Failed to open the deck: {e}"))?
            .map(|name| (*id, name))
            .ok_or_else(|| "That deck no longer exists. Choose another one.".to_string()),
        DeckChoice::New(name) if name.trim().is_empty() => Err("The new deck needs a name.".to_string()),
        DeckChoice::New(name) => NormalDeck::insert(conn, name.trim()).map(|deck| (deck.id, deck.name)),
    }
}

fn fronts_in_deck(conn: &Connection, deck_id: i64) -> Result<HashSet<String>, String> {
    let read = || {
        conn.prepare("SELECT front FROM normal_cards WHERE deck_id = ?1")?
            .query_map([deck_id], |row| row.get::<_, String>(0))?
            .map(|front| front.map(|text| text.trim().to_string()))
            .collect::<rusqlite::Result<_>>()
    };
    read().map_err(|e| format!("Failed to read the deck: {e}"))
}

/// Saves the cards the user kept, all at once or not at all, and clears the draft.
pub fn accept(
    root: &Path,
    id: &str,
    conn: &Connection,
    deck: &DeckChoice,
    cards: &[Flashcard],
) -> Result<AddedFlashcards, String> {
    if cards.is_empty() {
        return Err("Choose at least one card to add.".to_string());
    }

    inbox::accept(root, id, conn, |tx, _: &FlashcardSet| {
        let (deck_id, deck_name) = find_or_create_deck(tx, deck)?;
        let mut fronts = fronts_in_deck(tx, deck_id)?;
        let mut added = 0;
        for card in cards {
            if fronts.insert(card.front.trim().to_string()) {
                NormalCard::insert(tx, deck_id, &card.front, &card.back, None)?;
                added += 1;
            }
        }
        Ok(AddedFlashcards { deck_name, added, skipped: cards.len() - added })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::tests::TempInbox;
    use crate::models::today;

    fn card(front: &str) -> Flashcard {
        Flashcard { front: front.into(), back: "<p>Answer</p>".into() }
    }

    fn set(fronts: &[&str]) -> FlashcardSet {
        FlashcardSet { deck_name: "Python".into(), cards: fronts.iter().map(|f| card(f)).collect() }
    }

    fn database() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        for migration in [
            include_str!("../migrations/V4__add_normal_deck_tables.sql"),
            include_str!("../migrations/V5__redesign_normal_cards.sql"),
            include_str!("../migrations/V6__add_image_support_to_normal_cards.sql"),
        ] {
            conn.execute_batch(migration).unwrap();
        }
        conn
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0)).unwrap()
    }

    fn waiting(inbox: &TempInbox) -> usize {
        inbox::list::<FlashcardSet>(&inbox.0).unwrap().len()
    }

    #[test]
    fn reports_every_problem_at_once() {
        assert!(set(&["a", "b"]).validate().is_ok());
        assert!(set(&[]).validate().is_err());
        let mut bad = set(&["a", " a ", ""]);
        bad.deck_name = " ".into();
        bad.cards[0].back = String::new();
        assert_eq!(bad.validate().unwrap_err().len(), 4);
    }

    #[test]
    fn saves_only_the_kept_cards_as_new_cards_in_a_new_deck() {
        let inbox = TempInbox::new();
        let conn = database();
        let draft = inbox::add(&inbox.0, set(&["a", "b", "c"])).unwrap();

        let kept = [card("a"), card("c")];
        let result = accept(&inbox.0, &draft.id, &conn, &DeckChoice::New(" Python ".into()), &kept).unwrap();
        assert_eq!((result.deck_name.as_str(), result.added, result.skipped), ("Python", 2, 0));
        assert_eq!(count(&conn, "normal_cards"), 2);
        assert_eq!(waiting(&inbox), 0);

        let schedule: (f64, i64, i64, u64) = conn
            .query_row(
                "SELECT ease_factor, repetitions, interval, due_date FROM normal_cards LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(schedule, (2.5, 0, 1, today()));
    }

    #[test]
    fn skips_cards_already_in_the_chosen_deck() {
        let inbox = TempInbox::new();
        let conn = database();
        let deck = NormalDeck::insert(&conn, "Python").unwrap();
        NormalCard::insert(&conn, deck.id, "a", "<p>Old</p>", None).unwrap();
        let draft = inbox::add(&inbox.0, set(&["a", "b"])).unwrap();

        let kept = [card("a"), card("b")];
        let result = accept(&inbox.0, &draft.id, &conn, &DeckChoice::Existing(deck.id), &kept).unwrap();
        assert_eq!((result.added, result.skipped), (1, 1));
        assert_eq!(count(&conn, "normal_decks"), 1);
        assert_eq!(count(&conn, "normal_cards"), 2);
    }

    #[test]
    fn a_failed_save_keeps_the_draft_and_creates_nothing() {
        let inbox = TempInbox::new();
        let conn = database();
        let draft = inbox::add(&inbox.0, set(&["a"])).unwrap();
        let kept = [card("a")];

        assert!(accept(&inbox.0, &draft.id, &conn, &DeckChoice::Existing(99), &kept).is_err());
        assert!(accept(&inbox.0, &draft.id, &conn, &DeckChoice::New(" ".into()), &kept).is_err());
        assert!(accept(&inbox.0, &draft.id, &conn, &DeckChoice::New("New".into()), &[]).is_err());
        conn.execute_batch("ALTER TABLE normal_cards RENAME COLUMN back TO other").unwrap();
        assert!(accept(&inbox.0, &draft.id, &conn, &DeckChoice::New("New".into()), &kept).is_err());

        assert_eq!(count(&conn, "normal_decks"), 0);
        assert_eq!(waiting(&inbox), 1);
    }

    #[test]
    fn reads_the_deck_choice_sent_by_the_app() {
        let existing: DeckChoice = serde_json::from_str(r#"{"existing":3}"#).unwrap();
        assert!(matches!(existing, DeckChoice::Existing(3)));
        let new: DeckChoice = serde_json::from_str(r#"{"new":"Rust"}"#).unwrap();
        assert!(matches!(new, DeckChoice::New(name) if name == "Rust"));
    }
}
