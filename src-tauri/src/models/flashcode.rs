use chrono::{DateTime, Utc};
use std::time::SystemTime;

use rusqlite::{params, Connection, Error};
use serde::{Deserialize, Serialize};

use crate::{
    database::DatabaseConnection,
    sm2::{calculate_sm2, next_due_date, Answer},
};

#[derive(Debug, Serialize, Deserialize)]
pub struct Flashcode {
    pub id: i64,
    pub front: String,
    pub back: String,
    pub deck_id: i64,
    pub language: String,
    pub ease_factor: f32,
    pub repetitions: u32,
    pub interval: u32,
    pub created_at: String,
    pub due_date: u64,
    pub is_reversed: bool,
}

impl Flashcode {
    pub fn default() -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("Time went backwards");

        let due_date = seconds_to_days(now.as_secs());
        let now_iso: DateTime<Utc> = Utc::now();
        let created_at = now_iso.to_rfc3339(); // ISO 8601 format

        Flashcode {
            id: -1,
            front: String::new(),
            back: String::new(),
            deck_id: -1,
            language: String::new(),
            ease_factor: 2.5,
            repetitions: 0,
            interval: 1,
            created_at,
            due_date,
            is_reversed: false,
        }
    }

    pub fn create(
        db: &DatabaseConnection,
        front: &str,
        back: &str,
        deck_id: i64,
        language: &str,
        is_reversed: bool,
    ) -> Result<Self, Error> {
        Self::insert(db.get_connection(), front, back, deck_id, language, is_reversed)
    }

    pub fn insert(
        conn: &Connection,
        front: &str,
        back: &str,
        deck_id: i64,
        language: &str,
        is_reversed: bool,
    ) -> Result<Self, Error> {
        let new_flashcode = Flashcode {
            id: conn.last_insert_rowid(),
            front: front.to_string(),
            back: back.to_string(),
            deck_id,
            language: language.to_string(),
            ..Flashcode::default()
        };

        conn.execute(
            "INSERT INTO flashcodes (
                front,
                back, 
                deck_id,
                language,
                ease_factor,
                repetitions,
                interval,
                created_at,
                due_date
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
            )",
            params![
                new_flashcode.front,
                new_flashcode.back,
                new_flashcode.deck_id,
                new_flashcode.language,
                new_flashcode.ease_factor,
                new_flashcode.repetitions,
                new_flashcode.interval,
                new_flashcode.created_at,
                new_flashcode.due_date,
            ],
        )?;

        if is_reversed {
            conn.execute(
                "INSERT INTO flashcodes (
                    front,
                    back, 
                    deck_id,
                    language,
                    ease_factor,
                    repetitions,
                    interval,
                    created_at,
                    due_date,
                    is_reversed
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10
                )",
                params![
                    new_flashcode.back,
                    new_flashcode.front,
                    new_flashcode.deck_id,
                    new_flashcode.language,
                    new_flashcode.ease_factor,
                    new_flashcode.repetitions,
                    new_flashcode.interval,
                    new_flashcode.created_at,
                    new_flashcode.due_date,
                    is_reversed
                ],
            )?;
        }

        Ok(new_flashcode)
    }

    pub fn get(db: &DatabaseConnection, id: i64) -> Result<Self, Error> {
        let conn = db.get_connection();
        conn.query_row(
            "SELECT 
                id, 
                front, 
                back, 
                deck_id, 
                language, 
                ease_factor, 
                repetitions, 
                interval, 
                created_at, 
                due_date, 
                is_reversed 
            FROM flashcodes WHERE id = ?1",
            params![id],
            |row| {
                Ok(Flashcode {
                    id: row.get("id")?,
                    front: row.get("front")?,
                    back: row.get("back")?,
                    deck_id: row.get("deck_id")?,
                    language: row.get("language")?,
                    ease_factor: row.get("ease_factor")?,
                    repetitions: row.get("repetitions")?,
                    interval: row.get("interval")?,
                    created_at: row.get("created_at")?,
                    due_date: row.get("due_date")?,
                    is_reversed: row.get("is_reversed")?,
                })
            },
        )
    }

    pub fn get_by_deck_id(db: &DatabaseConnection, deck_id: i64) -> Result<Vec<Self>, Error> {
        let conn = db.get_connection();

        let mut stmt = conn.prepare(
            "SELECT 
                id, 
                front, 
                back, 
                deck_id, 
                language, 
                ease_factor, 
                repetitions, 
                interval, 
                created_at, 
                due_date, 
                is_reversed 
            FROM flashcodes WHERE deck_id = ?1",
        )?;

        let flashcodes = stmt.query_map(params![deck_id], |row| {
            Ok(Flashcode {
                id: row.get("id")?,
                front: row.get("front")?,
                back: row.get("back")?,
                deck_id: row.get("deck_id")?,
                language: row.get("language")?,
                ease_factor: row.get("ease_factor")?,
                repetitions: row.get("repetitions")?,
                interval: row.get("interval")?,
                created_at: row.get("created_at")?,
                due_date: row.get("due_date")?,
                is_reversed: row.get("is_reversed")?,
            })
        })?;

        let mut results: Vec<Flashcode> = Vec::new();

        for item in flashcodes {
            results.push(item?);
        }

        Ok(results)
    }

    pub fn get_all_queues_cards(
        db: &DatabaseConnection,
        deck_id: i64,
    ) -> Result<(Vec<Flashcode>, usize, usize, usize), rusqlite::Error> {
        // Step 1: Retrieve all cards from the database filtered by deck_id
        let cards = Flashcode::get_by_deck_id(db, deck_id)?;

        // Step 2: Build queues using the queue_builder method
        let queues = crate::build_queues(cards);

        let (new_count, learning_count, review_count) = queues.counts();

        // Step 3: Merge the queues
        let merged_cards = crate::merge_queues(queues);

        // Step 5: Return the merged cards and counts
        Ok((merged_cards, new_count, learning_count, review_count))
    }

    pub fn update(&self, db: &DatabaseConnection) -> Result<String, Error> {
        let conn = db.get_connection();

        conn.execute(
            "UPDATE flashcodes SET front = ?1, back = ?2, language = ?3 WHERE id = ?4",
            params![&self.front, &self.back, &self.language, &self.id],
        )?;

        Ok("Flashcode has been updated successfully".to_string())
    }

    pub fn update_based_on_answer(
        db: &DatabaseConnection,
        id: &str,
        answer: Answer,
    ) -> Result<String, Error> {
        let conn = db.get_connection();

        let flashcode = conn.query_row(
            "SELECT 
                id, 
                ease_factor, 
                repetitions, 
                interval, 
                due_date, 
                is_reversed
            FROM flashcodes WHERE id = ?1",
            params![id],
            |row| {
                Ok(Flashcode {
                    id: row.get("id")?,
                    ease_factor: row.get("ease_factor")?,
                    repetitions: row.get("repetitions")?,
                    interval: row.get("interval")?,
                    due_date: row.get("due_date")?,
                    is_reversed: row.get("is_reversed")?,
                    ..Flashcode::default()
                })
            },
        );

        match flashcode {
            Ok(flashcode) => {
                let previous_interval = flashcode.interval;
                let previous_ease_factor = flashcode.ease_factor;
                let previous_repetitions = flashcode.repetitions;

                let result = calculate_sm2(
                    previous_interval,
                    previous_ease_factor,
                    previous_repetitions,
                    today().saturating_sub(flashcode.due_date),
                    answer,
                );

                // Calculate the new values based on the answer
                let due = next_due_date(today(), result.interval);

                conn.execute(
                    "UPDATE flashcodes SET 
                        ease_factor = ?1, 
                        repetitions = ?2, 
                        interval = ?3, 
                        due_date = ?4 
                    WHERE id = ?5",
                    params![
                        result.ease_factor,
                        result.repetitions,
                        result.interval,
                        due,
                        id
                    ],
                )?;
            }
            Err(e) => {
                eprintln!("Error retrieving flashcode: {}", e);
                return Err(Error::QueryReturnedNoRows);
            }
        };

        Ok("Flashcode has been updated successfully".to_string())
    }

    pub fn delete_by_id(db: &DatabaseConnection, id: i64) -> Result<String, Error> {
        let conn = db.get_connection();

        conn.execute("DELETE FROM flashcodes WHERE id = ?1", params![id])?;

        Ok("Flashcode has been deleted successfully".to_string())
    }

    // function to get flashcard counts based
    pub fn get_flashcard_count_by_category(
        db: &DatabaseConnection,
        deck_id: i64,
    ) -> Result<(usize, usize, usize), Error> {
        let conn = db.get_connection();

        let new_count = conn.query_row(
            "SELECT COUNT(*) FROM flashcodes WHERE deck_id = ?1 AND repetitions = 0",
            params![deck_id],
            |row| row.get(0),
        )?;

        let learning_count = conn.query_row(
            "SELECT COUNT(*) FROM flashcodes WHERE deck_id = ?1 AND repetitions = 1",
            params![deck_id],
            |row| row.get(0),
        )?;

        let review_count = conn.query_row(
            "SELECT COUNT(*) FROM flashcodes WHERE deck_id = ?1 AND repetitions >= 2 AND due_date <= ?2",
            params![deck_id, today()],
            |row| row.get(0),
        )?;

        Ok((new_count, learning_count, review_count))
    }
}

// the current day, in the same unit as due_date
pub fn today() -> u64 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("Time went backwards");
    seconds_to_days(now.as_secs())
}

// function to convert seconds into days
pub fn seconds_to_days(seconds: u64) -> u64 {
    seconds / 86400
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NormalCard;

    /// One card per (repetitions, days until due), in both card tables.
    fn db_with_cards(cards: &[(u32, i64)]) -> DatabaseConnection {
        let db = DatabaseConnection::in_memory();
        let conn = db.get_connection();
        conn.execute_batch(
            "INSERT INTO decks (id, name) VALUES (1, 'Code');
             INSERT INTO normal_decks (id, name) VALUES (1, 'Normal');",
        )
        .unwrap();
        for (repetitions, offset) in cards {
            let due = today() as i64 + offset;
            for table in ["flashcodes", "normal_cards"] {
                conn.execute(
                    &format!(
                        "INSERT INTO {table} (front, back, deck_id, repetitions, interval, due_date)
                         VALUES ('q', 'a', 1, ?1, 6, ?2)"
                    ),
                    params![repetitions, due],
                )
                .unwrap();
            }
        }
        db
    }

    #[test]
    fn deck_list_counts_match_the_study_queue() {
        // Learning cards count even before their due date; reviews (2+) only once due.
        let db = db_with_cards(&[(0, 0), (1, 0), (1, 1), (2, -1), (3, -183), (7, 0), (3, 5)]);

        let counts = Flashcode::get_flashcard_count_by_category(&db, 1).unwrap();
        assert_eq!(counts, (1, 2, 3));

        let (cards, new, learning, review) = Flashcode::get_all_queues_cards(&db, 1).unwrap();
        assert_eq!((new, learning, review), counts);
        assert_eq!(cards.len(), 6);

        let normal = NormalCard::get_queues_for_today(&db, 1).unwrap();
        assert_eq!((normal.new, normal.learning, normal.to_review), counts);
        assert_eq!(normal.cards.len(), 6);
    }

    #[test]
    fn answering_an_overdue_card_schedules_it_in_the_future() {
        // Interval 6 with the late credit capped at 6 days: (6 + 6 / 2) * 2.5
        let db = db_with_cards(&[(2, -183)]);
        Flashcode::update_based_on_answer(&db, "1", Answer::Good).unwrap();
        NormalCard::update_based_on_answer(&db, 1, Answer::Good).unwrap();

        assert_eq!(Flashcode::get(&db, 1).unwrap().due_date, today() + 23);
        assert_eq!(
            NormalCard::get_by_deck_id(&db, 1).unwrap()[0].due_date,
            today() + 23
        );
    }

    #[test]
    fn a_card_stays_in_learning_until_passed_twice() {
        let db = db_with_cards(&[(0, 0)]);
        // Answers the card in both tables and returns the (new, learning, review) counts.
        let answer = |answer: Answer| {
            Flashcode::update_based_on_answer(&db, "1", answer).unwrap();
            NormalCard::update_based_on_answer(&db, 1, answer).unwrap();
            let (_, new, learning, review) = Flashcode::get_all_queues_cards(&db, 1).unwrap();
            let normal = NormalCard::get_queues_for_today(&db, 1).unwrap();
            assert_eq!(
                (normal.new, normal.learning, normal.to_review),
                (new, learning, review)
            );
            (new, learning, review)
        };

        assert_eq!(answer(Answer::Hard), (1, 0, 0));
        // First pass: still shown the same day, now as a learning card.
        assert_eq!(answer(Answer::Good), (0, 1, 0));
        assert_eq!(answer(Answer::Hard), (0, 1, 0));
        // Second pass: moves to review and waits a day.
        assert_eq!(answer(Answer::Good), (0, 0, 0));
        assert_eq!(Flashcode::get(&db, 1).unwrap().due_date, today() + 1);
    }

    #[test]
    fn forgetting_a_review_card_restarts_learning() {
        let db = db_with_cards(&[(4, -2)]);
        Flashcode::update_based_on_answer(&db, "1", Answer::Again).unwrap();
        let (_, new, learning, review) = Flashcode::get_all_queues_cards(&db, 1).unwrap();
        assert_eq!((new, learning, review), (1, 0, 0));
    }
}
