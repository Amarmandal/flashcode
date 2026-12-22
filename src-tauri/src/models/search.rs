use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::database::DatabaseConnection;

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub enum SearchType {
    Card,
    Deck,
    NormalCard,
    NormalDeck,
}

impl SearchType {
    fn is_deck(&self) -> bool {
        matches!(self, SearchType::Deck | SearchType::NormalDeck)
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub id: String,
    pub title: String,
    pub entity_type: SearchType,
    pub deck_id: String,
    pub card_count: i32,
}

impl SearchResult {
    pub fn search(db: &DatabaseConnection, keyword: String) -> Result<Vec<SearchResult>, String> {
        let mut results = Self::search_decks(
            db,
            "SELECT id, name, (SELECT COUNT(*) FROM flashcodes WHERE deck_id = decks.id AND is_reversed = 0)
             FROM decks WHERE name LIKE ?1",
            &keyword,
            || SearchType::Deck,
        )?;
        results.extend(Self::search_decks(
            db,
            "SELECT id, name, (SELECT COUNT(*) FROM normal_cards WHERE deck_id = normal_decks.id)
             FROM normal_decks WHERE name LIKE ?1",
            &keyword,
            || SearchType::NormalDeck,
        )?);
        results.extend(Self::search_cards(db, &keyword)?);
        results.extend(Self::search_normal_cards(db, &keyword)?);

        // Decks first, then by title
        results.sort_by(|a, b| {
            b.entity_type
                .is_deck()
                .cmp(&a.entity_type.is_deck())
                .then_with(|| a.title.cmp(&b.title))
        });
        Ok(results)
    }

    fn search_decks(
        db: &DatabaseConnection,
        query: &str,
        keyword: &str,
        entity_type: fn() -> SearchType,
    ) -> Result<Vec<SearchResult>, String> {
        let mut stmt = db
            .get_connection()
            .prepare(query)
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![format!("%{}%", keyword)], |row| {
                let id = row.get::<_, i64>(0)?.to_string();
                Ok(SearchResult {
                    deck_id: id.clone(),
                    id,
                    title: row.get(1)?,
                    entity_type: entity_type(),
                    card_count: row.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    fn search_cards(db: &DatabaseConnection, keyword: &str) -> Result<Vec<SearchResult>, String> {
        let mut stmt = db
            .get_connection()
            .prepare(
                "SELECT id, front, deck_id FROM flashcodes
                 WHERE (front LIKE ?1 OR back LIKE ?1) AND is_reversed = 0",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![format!("%{}%", keyword)], |row| {
                Ok(SearchResult {
                    id: row.get::<_, i64>(0)?.to_string(),
                    title: row.get(1)?,
                    entity_type: SearchType::Card,
                    deck_id: row.get::<_, i64>(2)?.to_string(),
                    card_count: 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    fn search_normal_cards(
        db: &DatabaseConnection,
        keyword: &str,
    ) -> Result<Vec<SearchResult>, String> {
        let mut stmt = db
            .get_connection()
            .prepare(
                "SELECT id, front, deck_id, back FROM normal_cards
                 WHERE front LIKE ?1 OR back LIKE ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![format!("%{}%", keyword)], |row| {
                Ok((
                    SearchResult {
                        id: row.get::<_, i64>(0)?.to_string(),
                        title: row.get(1)?,
                        entity_type: SearchType::NormalCard,
                        deck_id: row.get::<_, i64>(2)?.to_string(),
                        card_count: 0,
                    },
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        let needle = keyword.to_lowercase();
        let mut results = Vec::new();
        for row in rows {
            let (result, back) = row.map_err(|e| e.to_string())?;
            // The back is rich text, so ignore matches inside tags and embedded images.
            if result.title.to_lowercase().contains(&needle)
                || strip_tags(&back).to_lowercase().contains(&needle)
            {
                results.push(result);
            }
        }
        Ok(results)
    }
}

/// Removes HTML tags. A `<` that does not start a tag, as in `a < b`, is kept.
fn strip_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let is_tag = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match rest.find('>') {
            Some(end) if is_tag => rest = &rest[end + 1..],
            _ => {
                text.push('<');
                rest = &rest[1..];
            }
        }
    }
    text.push_str(rest);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cards_in_both_sections_with_their_deck() {
        let db = DatabaseConnection::in_memory();
        db.get_connection()
            .execute_batch(
                "INSERT INTO decks (id, name) VALUES (7, 'Drills');
                 INSERT INTO flashcodes (id, front, back, deck_id) VALUES (3, 'Group Anagrams', 'code', 7);
                 INSERT INTO normal_decks (id, name) VALUES (9, 'Anagram theory');
                 INSERT INTO normal_cards (id, deck_id, front, back) VALUES
                    (4, 9, 'Definition', '<p>An <strong>anagram</strong> reorders letters</p>'),
                    (5, 9, 'Picture', '<img src=\"data:anagram\">');",
            )
            .unwrap();

        let found: Vec<_> = SearchResult::search(&db, "anagram".into())
            .unwrap()
            .into_iter()
            .map(|r| (r.entity_type, r.id, r.deck_id))
            .collect();

        assert_eq!(
            found,
            vec![
                (SearchType::NormalDeck, "9".to_string(), "9".to_string()),
                (SearchType::NormalCard, "4".to_string(), "9".to_string()),
                (SearchType::Card, "3".to_string(), "7".to_string()),
            ]
        );
    }

    #[test]
    fn strip_tags_keeps_comparisons() {
        assert_eq!(strip_tags("<p>a < b</p>"), "a < b");
    }
}
