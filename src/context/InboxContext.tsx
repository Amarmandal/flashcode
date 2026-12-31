import React, { createContext, ReactNode, useCallback, useContext, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { notifications } from '@mantine/notifications';
import { AddedCards, CardSet, CodeCard, DeckChoice, Draft, Flashcard, Inbox } from '../types/inbox';
import { CreateQuizPayload, QuizWithQuestions } from '../types/quiz';
import { SuccessApiResponse } from '../types/successApiResponse';

/** AI apps send content as files written by another process, so the inbox is checked regularly. */
const CHECK_INTERVAL_MS = 5000;

const EMPTY_INBOX: Inbox = { quizzes: [], flashcards: [], codeCards: [] };

interface InboxContextType extends Inbox {
  acceptQuiz: (id: string) => Promise<void>;
  discardQuiz: (id: string) => Promise<void>;
  acceptFlashcards: (id: string, deck: DeckChoice, cards: Flashcard[]) => Promise<AddedCards>;
  discardFlashcards: (id: string) => Promise<void>;
  acceptCodeCards: (id: string, deck: DeckChoice, cards: CodeCard[]) => Promise<AddedCards>;
  discardCodeCards: (id: string) => Promise<void>;
}

const InboxContext = createContext<InboxContextType | undefined>(undefined);

export const questionCount = (quiz: CreateQuizPayload): string =>
  `${quiz.questions.length} ${quiz.questions.length === 1 ? 'question' : 'questions'}`;

export const cardCount = (count: number): string => `${count} ${count === 1 ? 'card' : 'cards'}`;

/** One message however many drafts arrived, because an AI app can send a lot of them at once. */
export const describeArrivals = ({
  quizzes,
  flashcards,
  codeCards,
}: Inbox): { title: string; message: string } | null => {
  const cardSet = <T,>({ content: { deckName, cards } }: Draft<CardSet<T>>): string =>
    `${deckName} (${cardCount(cards.length)})`;
  const arrivals = [
    ...quizzes.map(({ content }) => ({
      kind: 'quiz',
      page: 'Quizzes',
      name: `${content.title} (${questionCount(content)})`,
    })),
    ...flashcards.map((draft) => ({ kind: 'flashcards', page: 'Flashcards', name: cardSet(draft) })),
    ...codeCards.map((draft) => ({ kind: 'code cards', page: 'Code decks', name: cardSet(draft) })),
  ];

  if (arrivals.length === 0) return null;
  if (arrivals.length === 1) {
    const [{ kind, page, name }] = arrivals;
    return { title: `New ${kind} to review`, message: `${name} is waiting on the ${page} page.` };
  }

  const pages = [...new Set(arrivals.map(({ page }) => page))];
  const counts = pages.map((page) => `${arrivals.filter((item) => item.page === page).length} on the ${page} page`);
  return { title: `${arrivals.length} new items to review`, message: `${counts.join(', ')}.` };
};

const draftIds = ({ quizzes, flashcards, codeCards }: Inbox): string =>
  [...quizzes, ...flashcards, ...codeCards].map((draft) => draft.id).join();

export const InboxProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const [inbox, setInbox] = useState<Inbox>(EMPTY_INBOX);
  const announcedIds = useRef(new Set<string>());

  const announce = useCallback(({ quizzes, flashcards, codeCards }: Inbox) => {
    const isNew = ({ id }: { id: string }): boolean => !announcedIds.current.has(id);
    const arrived: Inbox = {
      quizzes: quizzes.filter(isNew),
      flashcards: flashcards.filter(isNew),
      codeCards: codeCards.filter(isNew),
    };
    const arrivals = describeArrivals(arrived);
    if (!arrivals) return;

    [...arrived.quizzes, ...arrived.flashcards, ...arrived.codeCards].forEach(({ id }) => announcedIds.current.add(id));
    notifications.show({ ...arrivals, color: 'teal' });
  }, []);

  const refresh = useCallback(async () => {
    try {
      const { data: next } = await invoke<SuccessApiResponse<Inbox>>('get_inbox');
      announce(next);

      // Keep the same object when nothing changed, so regular checks do not re-render the app
      setInbox((prev) => (draftIds(prev) === draftIds(next) ? prev : next));
    } catch (err) {
      console.warn('Failed to check the inbox:', err);
    }
  }, [announce]);

  useEffect(() => {
    refresh();
    const intervalId = window.setInterval(refresh, CHECK_INTERVAL_MS);
    window.addEventListener('focus', refresh);
    return () => {
      clearInterval(intervalId);
      window.removeEventListener('focus', refresh);
    };
  }, [refresh]);

  const acceptQuiz = useCallback(
    async (id: string) => {
      await invoke<SuccessApiResponse<QuizWithQuestions>>('accept_quiz_draft', { id });
      await refresh();
    },
    [refresh]
  );

  const discardQuiz = useCallback(
    async (id: string) => {
      await invoke<SuccessApiResponse<string>>('discard_quiz_draft', { id });
      await refresh();
    },
    [refresh]
  );

  const acceptFlashcards = useCallback(
    async (id: string, deck: DeckChoice, cards: Flashcard[]) => {
      const res = await invoke<SuccessApiResponse<AddedCards>>('accept_flashcard_draft', { id, deck, cards });
      await refresh();
      return res.data;
    },
    [refresh]
  );

  const discardFlashcards = useCallback(
    async (id: string) => {
      await invoke<SuccessApiResponse<string>>('discard_flashcard_draft', { id });
      await refresh();
    },
    [refresh]
  );

  const acceptCodeCards = useCallback(
    async (id: string, deck: DeckChoice, cards: CodeCard[]) => {
      const res = await invoke<SuccessApiResponse<AddedCards>>('accept_code_card_draft', { id, deck, cards });
      await refresh();
      return res.data;
    },
    [refresh]
  );

  const discardCodeCards = useCallback(
    async (id: string) => {
      await invoke<SuccessApiResponse<string>>('discard_code_card_draft', { id });
      await refresh();
    },
    [refresh]
  );

  return (
    <InboxContext.Provider
      value={{
        ...inbox,
        acceptQuiz,
        discardQuiz,
        acceptFlashcards,
        discardFlashcards,
        acceptCodeCards,
        discardCodeCards,
      }}
    >
      {children}
    </InboxContext.Provider>
  );
};

export const useInbox = (): InboxContextType => {
  const context = useContext(InboxContext);
  if (!context) {
    throw new Error('useInbox must be used within an InboxProvider');
  }
  return context;
};
