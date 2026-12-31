import { describe, expect, it } from 'vitest';
import { CardSet, CodeCard, Draft, Flashcard } from '../../types/inbox';
import { CreateQuizPayload } from '../../types/quiz';
import { describeArrivals } from '../InboxContext';

const draft = <T>(content: T): Draft<T> => ({ id: '1', receivedAt: '', content });
const quiz: Draft<CreateQuizPayload> = draft({ title: 'Ownership', questions: [] });
const flashcards: Draft<CardSet<Flashcard>> = draft({ deckName: 'Rust', cards: [{ front: 'a', back: 'b' }] });
const codeCards: Draft<CardSet<CodeCard>> = draft({ deckName: 'Loops', cards: [] });

describe('describeArrivals', () => {
  it('says nothing when nothing arrived', () => {
    expect(describeArrivals({ quizzes: [], flashcards: [], codeCards: [] })).toBeNull();
  });

  it('names a single arrival', () => {
    expect(describeArrivals({ quizzes: [quiz], flashcards: [], codeCards: [] })).toEqual({
      title: 'New quiz to review',
      message: 'Ownership (0 questions) is waiting on the Quizzes page.',
    });
    expect(describeArrivals({ quizzes: [], flashcards: [flashcards], codeCards: [] })).toEqual({
      title: 'New flashcards to review',
      message: 'Rust (1 card) is waiting on the Flashcards page.',
    });
    expect(describeArrivals({ quizzes: [], flashcards: [], codeCards: [codeCards] })).toEqual({
      title: 'New code cards to review',
      message: 'Loops (0 cards) is waiting on the Code decks page.',
    });
  });

  it('combines many arrivals into one message', () => {
    const many = { quizzes: [quiz], flashcards: [], codeCards: Array.from({ length: 99 }, () => codeCards) };
    expect(describeArrivals(many)).toEqual({
      title: '100 new items to review',
      message: '1 on the Quizzes page, 99 on the Code decks page.',
    });
  });
});
