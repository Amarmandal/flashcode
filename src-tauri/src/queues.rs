#![allow(dead_code)]
use std::{
    collections::VecDeque,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{seconds_to_days, Flashcode};

//add debug derive trait
#[derive(Debug)]
pub struct CardQueues {
    new: VecDeque<Flashcode>,
    learning: VecDeque<Flashcode>,
    review: VecDeque<Flashcode>,
}

impl CardQueues {
    fn new() -> Self {
        CardQueues {
            new: VecDeque::new(),
            learning: VecDeque::new(),
            review: VecDeque::new(),
        }
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        (self.new.len(), self.learning.len(), self.review.len())
    }

    pub fn add_new_card(&mut self, card: Flashcode) {
        self.new.push_back(card);
    }

    pub fn add_learning_card(&mut self, card: Flashcode) {
        self.learning.push_back(card);
    }

    pub fn add_review_card(&mut self, card: Flashcode) {
        self.review.push_back(card);
    }
}

pub fn build_queues(cards: Vec<Flashcode>) -> CardQueues {
    let mut queues = CardQueues::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Time went backward");
    let timestamp = now.as_secs();
    let today = seconds_to_days(timestamp);

    for card in cards {
        match card.repetitions {
            0 => {
                queues.add_new_card(card);
            }
            // Learning phase: shown until passed again, whatever the due date.
            1 => {
                queues.add_learning_card(card);
            }
            // Review phase: shown only once due.
            _ => {
                if card.due_date <= today {
                    queues.add_review_card(card);
                }
            }
        }
    }

    queues
        .new
        .make_contiguous()
        .sort_by_key(|card| card.repetitions);
    queues
        .learning
        .make_contiguous()
        .sort_by_key(|card| card.due_date);
    queues
        .review
        .make_contiguous()
        .sort_by_key(|card| card.due_date);

    queues
}

pub fn merge_queues(queue: CardQueues) -> Vec<Flashcode> {
    let mut merged = Vec::new();

    let mut new_iter = queue.new.into_iter();
    let mut learning_iter = queue.learning.into_iter();
    let review_iter = queue.review.into_iter();

    let mut new_option = new_iter.next();
    let mut learning_option = learning_iter.next();

    // Interleave new and learning cards
    while new_option.is_some() && learning_option.is_some() {
        if let Some(new_card) = new_option.take() {
            merged.push(new_card);
        }
        if let Some(learning_card) = learning_option.take() {
            merged.push(learning_card);
        }
        new_option = new_iter.next();
        learning_option = learning_iter.next();
    }

    // Add remaining card from current iteration if any
    if let Some(new_card) = new_option {
        merged.push(new_card);
    }
    if let Some(learning_card) = learning_option {
        merged.push(learning_card);
    }

    merged.extend(new_iter);
    merged.extend(learning_iter);
    merged.extend(review_iter);

    merged
}
