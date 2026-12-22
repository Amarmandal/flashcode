//! SM-2 scheduling with a separate learning phase, using Anki's default values.
//!
//! `repetitions` decides the phase of a card:
//!
//! | Phase        | Again               | Hard              | Good            | Easy                      |
//! |--------------|---------------------|-------------------|-----------------|---------------------------|
//! | 0: new       | stay at 0           | stay at 0         | go to 1         | review in 4 days          |
//! | 1: learning  | back to 0           | stay at 1         | review in 1 day | review in 4 days          |
//! | 2+: review   | back to 0, ease -0.2 | x 1.2, ease -0.15 | x ease          | x ease x 1.3, ease +0.15 |
//!
//! New and learning cards are always shown; only review cards wait for their due date.

use serde::Deserialize;

/// Cards with at least this many repetitions are in the review phase.
const REVIEW_PHASE: u32 = 2;

const GRADUATING_INTERVAL: u32 = 1;
const EASY_GRADUATING_INTERVAL: u32 = 4;
const MAX_INTERVAL: u32 = 36_500;

const MIN_EASE: f32 = 1.3;
const AGAIN_EASE_CHANGE: f32 = -0.2;
const HARD_EASE_CHANGE: f32 = -0.15;
const EASY_EASE_CHANGE: f32 = 0.15;

const HARD_MULTIPLIER: f64 = 1.2;
const EASY_BONUS: f64 = 1.3;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub enum Answer {
    Again,
    Hard,
    Good,
    Easy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SM2Result {
    pub interval: u32,
    pub ease_factor: f32,
    pub repetitions: u32,
}

/// The next review is counted from the day the card was answered, not from the
/// day it was due. Otherwise an overdue card would stay overdue after a review.
pub fn next_due_date(today: u64, interval: u32) -> u64 {
    today + u64::from(interval)
}

pub fn calculate_sm2(
    previous_interval: u32,
    ease_factor: f32,
    repetitions: u32,
    days_late: u64,
    feedback: Answer,
) -> SM2Result {
    if repetitions < REVIEW_PHASE {
        answer_learning(ease_factor, repetitions, feedback)
    } else {
        answer_review(previous_interval, ease_factor, repetitions, days_late, feedback)
    }
}

/// Learning answers never change the ease, so a card that was hard to learn is
/// not reviewed more often forever.
fn answer_learning(ease_factor: f32, repetitions: u32, feedback: Answer) -> SM2Result {
    let (repetitions, interval) = match feedback {
        Answer::Again => (0, GRADUATING_INTERVAL),
        Answer::Hard => (repetitions, GRADUATING_INTERVAL),
        Answer::Good => (repetitions + 1, GRADUATING_INTERVAL),
        Answer::Easy => (REVIEW_PHASE, EASY_GRADUATING_INTERVAL),
    };

    SM2Result {
        interval,
        ease_factor,
        repetitions,
    }
}

fn answer_review(
    previous_interval: u32,
    ease_factor: f32,
    repetitions: u32,
    days_late: u64,
    feedback: Answer,
) -> SM2Result {
    let interval = previous_interval.clamp(1, MAX_INTERVAL);
    let days = f64::from(interval);
    let ease = f64::from(ease_factor);

    // Recalling a card late shows it is known better than expected. The credit is
    // capped at one interval so a long break cannot push a card out by months.
    let late = days_late.min(u64::from(interval)) as f64;

    // Every pass adds at least a day, and a better answer always waits longer.
    let hard = whole_days(days * HARD_MULTIPLIER).max(interval + 1);
    let good = whole_days((days + late / 2.0) * ease).max(hard + 1);
    let easy = whole_days((days + late) * ease * EASY_BONUS).max(good + 1);

    let (interval, ease_change, repetitions) = match feedback {
        Answer::Again => (GRADUATING_INTERVAL, AGAIN_EASE_CHANGE, 0),
        Answer::Hard => (hard, HARD_EASE_CHANGE, repetitions + 1),
        Answer::Good => (good, 0.0, repetitions + 1),
        Answer::Easy => (easy, EASY_EASE_CHANGE, repetitions + 1),
    };

    SM2Result {
        interval: interval.min(MAX_INTERVAL),
        ease_factor: change_ease(ease_factor, ease_change),
        repetitions,
    }
}

fn whole_days(days: f64) -> u32 {
    days.round() as u32
}

fn change_ease(ease_factor: f32, change: f32) -> f32 {
    ((ease_factor + change).max(MIN_EASE) * 10000.0).round() / 10000.0
}

#[cfg(test)]
mod tests {
    use super::Answer::{Again, Easy, Good, Hard};
    use super::*;

    const ANSWERS: [Answer; 4] = [Again, Hard, Good, Easy];

    fn result(repetitions: u32, interval: u32, ease_factor: f32) -> SM2Result {
        SM2Result {
            interval,
            ease_factor,
            repetitions,
        }
    }

    /// Answers a new card on time; returns the intervals given in the review phase.
    fn review_intervals(answers: &[Answer]) -> (Vec<u32>, SM2Result) {
        let mut card = result(0, 1, 2.5);
        let mut intervals = Vec::new();
        for answer in answers {
            card = calculate_sm2(card.interval, card.ease_factor, card.repetitions, 0, *answer);
            if card.repetitions >= REVIEW_PHASE {
                intervals.push(card.interval);
            }
        }
        (intervals, card)
    }

    #[test]
    fn new_card() {
        assert_eq!(calculate_sm2(1, 2.5, 0, 0, Again), result(0, 1, 2.5));
        assert_eq!(calculate_sm2(1, 2.5, 0, 0, Hard), result(0, 1, 2.5));
        assert_eq!(calculate_sm2(1, 2.5, 0, 0, Good), result(1, 1, 2.5));
        assert_eq!(calculate_sm2(1, 2.5, 0, 0, Easy), result(2, 4, 2.5));
    }

    #[test]
    fn learning_card() {
        assert_eq!(calculate_sm2(1, 2.5, 1, 0, Again), result(0, 1, 2.5));
        assert_eq!(calculate_sm2(1, 2.5, 1, 0, Hard), result(1, 1, 2.5));
        assert_eq!(calculate_sm2(1, 2.5, 1, 0, Good), result(2, 1, 2.5));
        assert_eq!(calculate_sm2(1, 2.5, 1, 0, Easy), result(2, 4, 2.5));
    }

    #[test]
    fn review_card() {
        assert_eq!(calculate_sm2(10, 2.5, 4, 0, Again), result(0, 1, 2.3));
        assert_eq!(calculate_sm2(10, 2.5, 4, 0, Hard), result(5, 12, 2.35));
        assert_eq!(calculate_sm2(10, 2.5, 4, 0, Good), result(5, 25, 2.5));
        assert_eq!(calculate_sm2(10, 2.5, 4, 0, Easy), result(5, 33, 2.65));
    }

    #[test]
    fn intervals_match_anki_defaults() {
        assert_eq!(
            review_intervals(&[Good, Good, Good, Good, Good, Good]).0,
            [1, 3, 8, 20, 50]
        );
        assert_eq!(
            review_intervals(&[Good, Good, Hard, Hard, Hard]).0,
            [1, 2, 3, 4]
        );
    }

    #[test]
    fn struggling_while_learning_does_not_slow_the_card_down() {
        let (intervals, card) = review_intervals(&[Again, Again, Again, Good, Good, Good, Good]);
        assert_eq!(intervals, [1, 3, 8]);
        assert_eq!(card.ease_factor, 2.5);
    }

    #[test]
    fn repeated_failures_in_one_session_lower_the_ease_once() {
        let mut card = result(5, 40, 2.5);
        for _ in 0..3 {
            card = calculate_sm2(card.interval, card.ease_factor, card.repetitions, 0, Again);
        }
        assert_eq!(card, result(0, 1, 2.3));
    }

    #[test]
    fn late_reviews_get_credit_up_to_one_interval() {
        assert_eq!(calculate_sm2(10, 2.5, 4, 4, Hard).interval, 12);
        assert_eq!(calculate_sm2(10, 2.5, 4, 4, Good).interval, 30);
        assert_eq!(calculate_sm2(10, 2.5, 4, 4, Easy).interval, 46);
        assert_eq!(
            calculate_sm2(10, 2.5, 4, 183, Good),
            calculate_sm2(10, 2.5, 4, 10, Good)
        );
    }

    #[test]
    fn review_intervals_always_grow_and_better_answers_wait_longer() {
        for interval in (0..400).chain([36_000, MAX_INTERVAL - 3]) {
            for ease in [1.3, 1.5, 2.5, 3.5] {
                for late in [0, 1, 500] {
                    let next = |answer| calculate_sm2(interval, ease, 3, late, answer).interval;
                    assert!(next(Hard) > interval);
                    assert!(next(Good) > next(Hard) || next(Good) == MAX_INTERVAL);
                    assert!(next(Easy) > next(Good) || next(Easy) == MAX_INTERVAL);
                }
            }
        }
    }

    #[test]
    fn extreme_values_stay_in_bounds() {
        for answer in ANSWERS {
            let next = calculate_sm2(u32::MAX, 1.3, u32::MAX - 1, u64::MAX, answer);
            assert!((1..=MAX_INTERVAL).contains(&next.interval));
            assert!(next.ease_factor >= MIN_EASE);
        }
    }
}
