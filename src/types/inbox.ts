import { CreateQuizPayload } from './quiz';

/** Something an AI app sent, waiting for the user to review it. */
export interface Draft<T> {
  id: string;
  receivedAt: string;
  content: T;
}

export interface Flashcard {
  front: string;
  back: string;
}

export interface CodeCard {
  front: string;
  code: string;
  language: string;
}

export interface CardSet<T> {
  /** Suggested by the AI app, which cannot see the user's decks. */
  deckName: string;
  cards: T[];
}

export type DeckChoice = { existing: number } | { new: string };

export interface AddedCards {
  deckName: string;
  added: number;
  skipped: number;
}

export interface Inbox {
  quizzes: Draft<CreateQuizPayload>[];
  flashcards: Draft<CardSet<Flashcard>>[];
  codeCards: Draft<CardSet<CodeCard>>[];
}
