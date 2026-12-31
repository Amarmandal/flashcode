//! Flashcards and code cards from AI apps, waiting in the inbox for review.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use v_htmlescape::escape;

use crate::inbox::{self, too_long, InboxItem, MAX_LONG_TEXT, MAX_NAME, MAX_SHORT_TEXT};
use crate::models::{Deck, Flashcode, NormalCard, NormalDeck};

pub const MAX_CARDS: usize = 200;

/// The values of `LANGUAGES` in src/assets/language-constants.ts.
pub const LANGUAGES: [&str; 10] = [
    "javascript", "typescript", "python", "rust", "java", "cpp", "go", "php", "swift", "bash",
];

/// A kind of card. Each kind has its own inbox folder and its own decks.
pub trait Card: Serialize + DeserializeOwned {
    const FOLDER: &'static str;
    const DECK_TABLE: &'static str;
    const CARD_TABLE: &'static str;

    fn front(&self) -> &str;
    /// The answer, and what to call it in messages.
    fn back(&self) -> (&'static str, &str);
    /// What else is wrong with the card, e.g. "has no back".
    fn problems(&self) -> Vec<String>;
    fn create_deck(conn: &Connection, name: &str) -> Result<i64, String>;
    fn insert(&self, conn: &Connection, deck_id: i64) -> Result<(), String>;
}

/// Whether nothing is left without Markdown fences, which the app removes: a lone "```python\n```" is a blank card.
fn is_blank(text: &str) -> bool {
    text.lines().map(str::trim).all(|line| {
        // "```print(1)```" is not a fence, because it has text and then more backticks.
        line.is_empty() || line.starts_with("```") && !line.trim_start_matches('`').contains('`')
    })
}

/// In a draft, the back is the AI app's text. The app turns it into HTML when saving.
#[derive(Debug, Serialize, Deserialize)]
pub struct Flashcard {
    pub front: String,
    pub back: String,
}

impl Card for Flashcard {
    const FOLDER: &'static str = "flashcard-inbox";
    const DECK_TABLE: &'static str = "normal_decks";
    const CARD_TABLE: &'static str = "normal_cards";

    fn front(&self) -> &str {
        &self.front
    }

    fn back(&self) -> (&'static str, &str) {
        ("back", &self.back)
    }

    fn problems(&self) -> Vec<String> {
        if is_blank(&self.back) { vec!["has no back".to_string()] } else { Vec::new() }
    }

    fn create_deck(conn: &Connection, name: &str) -> Result<i64, String> {
        NormalDeck::insert(conn, name).map(|deck| deck.id)
    }

    fn insert(&self, conn: &Connection, deck_id: i64) -> Result<(), String> {
        NormalCard::insert(conn, deck_id, &self.front, &self.back, None).map(|_| ())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CodeCard {
    pub front: String,
    pub code: String,
    pub language: String,
}

impl Card for CodeCard {
    const FOLDER: &'static str = "code-card-inbox";
    const DECK_TABLE: &'static str = "decks";
    const CARD_TABLE: &'static str = "flashcodes";

    fn front(&self) -> &str {
        &self.front
    }

    fn back(&self) -> (&'static str, &str) {
        ("code", &self.code)
    }

    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if is_blank(&self.code) {
            problems.push("has no code".to_string());
        }
        if !LANGUAGES.contains(&self.language.as_str()) {
            problems.push(format!(
                "has the language \"{:.40}\"; use one of: {}",
                self.language,
                LANGUAGES.join(", ")
            ));
        }
        problems
    }

    fn create_deck(conn: &Connection, name: &str) -> Result<i64, String> {
        Deck::insert(conn, name).map(|deck| deck.id)
    }

    fn insert(&self, conn: &Connection, deck_id: i64) -> Result<(), String> {
        // Code is stored escaped, like cards made in the app.
        let code = escape(&self.code).to_string();
        Flashcode::insert(conn, &self.front, &code, deck_id, &self.language, false)
            .map(|_| ())
            .map_err(|e| format!("Failed to save card: {e}"))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardSet<C> {
    /// Only a suggestion: the helper cannot see the user's decks.
    pub deck_name: String,
    pub cards: Vec<C>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeckChoice {
    Existing(i64),
    New(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedCards {
    pub deck_name: String,
    pub added: usize,
    /// Cards whose front was already in the deck.
    pub skipped: usize,
}

impl<C: Card> InboxItem for CardSet<C> {
    const FOLDER: &'static str = C::FOLDER;

    fn validate(&self) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();

        if self.deck_name.trim().is_empty() {
            problems.push("The cards need a deck name.".to_string());
        }
        problems.extend(too_long("The deck name", &self.deck_name, MAX_NAME));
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
            let front = card.front().trim();
            if front.is_empty() {
                problems.push(format!("Card {number} has no front."));
            } else if let Some(first) = first_use.get(front) {
                problems.push(format!("Card {number} has the same front as card {first}."));
            } else {
                first_use.insert(front, number);
            }
            problems.extend(too_long(&format!("Card {number}'s front"), front, MAX_SHORT_TEXT));
            let (name, back) = card.back();
            problems.extend(too_long(&format!("Card {number}'s {name}"), back, MAX_LONG_TEXT));
            problems.extend(card.problems().iter().map(|problem| format!("Card {number} {problem}.")));
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }
}

fn find_or_create_deck<C: Card>(conn: &Connection, choice: &DeckChoice) -> Result<(i64, String), String> {
    match choice {
        DeckChoice::Existing(id) => conn
            .query_row(&format!("SELECT name FROM {} WHERE id = ?1", C::DECK_TABLE), [id], |row| row.get(0))
            .optional()
            .map_err(|e| format!("Failed to open the deck: {e}"))?
            .map(|name| (*id, name))
            .ok_or_else(|| "That deck no longer exists. Choose another one.".to_string()),
        DeckChoice::New(name) => match name.trim() {
            "" => Err("The new deck needs a name.".to_string()),
            name => C::create_deck(conn, name).map(|id| (id, name.to_string())),
        },
    }
}

fn fronts_in_deck<C: Card>(conn: &Connection, deck_id: i64) -> Result<HashSet<String>, String> {
    let read = || {
        conn.prepare(&format!("SELECT front FROM {} WHERE deck_id = ?1", C::CARD_TABLE))?
            .query_map([deck_id], |row| row.get::<_, String>(0))?
            .map(|front| front.map(|text| text.trim().to_string()))
            .collect::<rusqlite::Result<_>>()
    };
    read().map_err(|e| format!("Failed to read the deck: {e}"))
}

/// Saves the cards the user kept, all at once or not at all, and clears the draft.
pub fn accept<C: Card>(
    root: &Path,
    id: &str,
    conn: &Connection,
    deck: &DeckChoice,
    cards: &[C],
) -> Result<AddedCards, String> {
    if cards.is_empty() {
        return Err("Choose at least one card to add.".to_string());
    }

    inbox::accept(root, id, conn, |tx, _: &CardSet<C>| {
        let (deck_id, deck_name) = find_or_create_deck::<C>(tx, deck)?;
        let mut fronts = fronts_in_deck::<C>(tx, deck_id)?;
        let mut added = 0;
        for card in cards {
            if fronts.insert(card.front().trim().to_string()) {
                card.insert(tx, deck_id)?;
                added += 1;
            }
        }
        Ok(AddedCards { deck_name, added, skipped: cards.len() - added })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::DatabaseConnection;
    use crate::inbox::tests::TempInbox;
    use crate::models::today;

    fn flashcard(front: &str) -> Flashcard {
        Flashcard { front: front.into(), back: "<p>Answer</p>".into() }
    }

    fn code_card(front: &str) -> CodeCard {
        CodeCard { front: front.into(), code: "if a < b && \"x\":\n    pass".into(), language: "python".into() }
    }

    fn set<C>(cards: Vec<C>) -> CardSet<C> {
        CardSet { deck_name: "Python".into(), cards }
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0)).unwrap()
    }

    fn new_deck(name: &str) -> DeckChoice {
        DeckChoice::New(name.into())
    }

    /// Every rule that applies to both kinds of card.
    fn check_saving<C: Card>(make: fn(&str) -> C) {
        let inbox = TempInbox::new();
        let db = DatabaseConnection::in_memory();
        let conn = db.get_connection();
        let waiting = || inbox::list::<CardSet<C>>(&inbox.0).unwrap().len();
        let send = |fronts: &[&str]| {
            inbox::add(&inbox.0, set(fronts.iter().map(|f| make(f)).collect())).unwrap().id
        };

        // Only the kept cards are saved, as new cards in a new deck
        let id = send(&["a", "b", "c"]);
        let result = accept(&inbox.0, &id, conn, &new_deck(" Python "), &[make("a"), make("c")]).unwrap();
        assert_eq!((result.deck_name.as_str(), result.added, result.skipped), ("Python", 2, 0));
        assert_eq!((count(conn, C::CARD_TABLE), waiting()), (2, 0));
        let schedule: (f64, i64, i64, u64) = conn
            .query_row(
                &format!("SELECT ease_factor, repetitions, interval, due_date FROM {} LIMIT 1", C::CARD_TABLE),
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(schedule, (2.5, 0, 1, today()));

        // Cards already in the chosen deck are skipped
        let id = send(&["a", "b"]);
        let result = accept(&inbox.0, &id, conn, &DeckChoice::Existing(1), &[make("a"), make("b")]).unwrap();
        assert_eq!((result.added, result.skipped), (1, 1));
        assert_eq!((count(conn, C::DECK_TABLE), count(conn, C::CARD_TABLE)), (1, 3));

        // A failed save keeps the draft and creates nothing
        let id = send(&["z"]);
        assert!(accept(&inbox.0, &id, conn, &DeckChoice::Existing(99), &[make("z")]).is_err());
        assert!(accept(&inbox.0, &id, conn, &new_deck(" "), &[make("z")]).is_err());
        assert!(accept::<C>(&inbox.0, &id, conn, &new_deck("New"), &[]).is_err());
        conn.execute_batch(&format!("ALTER TABLE {} RENAME COLUMN back TO other", C::CARD_TABLE)).unwrap();
        assert!(accept(&inbox.0, &id, conn, &new_deck("New"), &[make("z")]).is_err());
        assert_eq!((count(conn, C::DECK_TABLE), waiting()), (1, 1));
    }

    #[test]
    fn saves_flashcards() {
        check_saving(flashcard);
    }

    #[test]
    fn saves_code_cards() {
        check_saving(code_card);
    }

    #[test]
    fn reports_every_problem_at_once() {
        assert!(set(vec![flashcard("a"), flashcard("b")]).validate().is_ok());
        assert!(set(Vec::<Flashcard>::new()).validate().is_err());
        let mut bad = set(vec![flashcard("a"), flashcard(" a "), flashcard("")]);
        bad.deck_name = " ".into();
        bad.cards[0].back = String::new();
        assert_eq!(bad.validate().unwrap_err().len(), 4);

        assert!(set(vec![code_card("a")]).validate().is_ok());
        let bad = set(vec![CodeCard { front: "a".into(), code: "\n".into(), language: "cobol".into() }]);
        assert_eq!(bad.validate().unwrap_err().len(), 2);
    }

    #[test]
    fn an_empty_code_block_is_not_an_answer() {
        for text in ["```python\n```", "```\n\n  \n```\n", "\n  ```c++\r\n  ```", "```", "``````", "````js\n````"] {
            let mut card = code_card("a");
            card.code = text.into();
            assert_eq!(set(vec![card]).validate().unwrap_err(), ["Card 1 has no code."], "{text:?}");
            let card = Flashcard { front: "a".into(), back: text.into() };
            assert_eq!(set(vec![card]).validate().unwrap_err(), ["Card 1 has no back."], "{text:?}");
        }
        for text in ["```python\nx = 1\n```", "```\n# TODO\n```", "}", "``", "```print(1)```", "Use:\n```\n```"] {
            let mut card = code_card("a");
            card.code = text.into();
            assert!(set(vec![card]).validate().is_ok(), "{text:?}");
        }
    }

    #[test]
    fn limits_how_long_each_text_can_be() {
        // Characters, not bytes
        let mut card = code_card(&"é".repeat(MAX_SHORT_TEXT));
        card.code = "é".repeat(MAX_LONG_TEXT);
        let mut cards = set(vec![card]);
        cards.deck_name = "é".repeat(MAX_NAME);
        assert!(cards.validate().is_ok());

        cards.deck_name.push('x');
        cards.cards[0].front.push('x');
        cards.cards[0].code.push('x');
        assert_eq!(
            cards.validate().unwrap_err(),
            [
                "The deck name has 201 characters; the limit is 200.",
                "Card 1's front has 2001 characters; the limit is 2000.",
                "Card 1's code has 20001 characters; the limit is 20000.",
            ]
        );
    }

    #[test]
    fn code_is_stored_like_code_added_in_the_app() {
        let inbox = TempInbox::new();
        let db = DatabaseConnection::in_memory();
        let id = inbox::add(&inbox.0, set(vec![code_card("a")])).unwrap().id;
        accept(&inbox.0, &id, db.get_connection(), &new_deck("Python"), &[code_card("a")]).unwrap();

        let saved = Flashcode::get(&db, 1).unwrap();
        assert_eq!(saved.back, "if a &lt; b &amp;&amp; &quot;x&quot;:\n    pass");
        assert_eq!((saved.language.as_str(), saved.is_reversed), ("python", false));
    }

    #[test]
    fn languages_match_the_app() {
        let source = include_str!("../../src/assets/language-constants.ts");
        let in_app: Vec<&str> = source
            .split("value: '")
            .skip(1)
            .filter_map(|rest| rest.split('\'').next())
            .collect();
        assert_eq!(in_app, LANGUAGES);
    }

    #[test]
    fn reads_the_deck_choice_sent_by_the_app() {
        let existing: DeckChoice = serde_json::from_str(r#"{"existing":3}"#).unwrap();
        assert!(matches!(existing, DeckChoice::Existing(3)));
        let new: DeckChoice = serde_json::from_str(r#"{"new":"Rust"}"#).unwrap();
        assert!(matches!(new, DeckChoice::New(name) if name == "Rust"));
    }
}
