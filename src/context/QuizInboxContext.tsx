import React, { createContext, ReactNode, useCallback, useContext, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { notifications } from '@mantine/notifications';
import { QuizDraft, QuizWithQuestions } from '../types/quiz';
import { SuccessApiResponse } from '../types/successApiResponse';

/** Quizzes arrive as files written by another process, so the inbox is checked regularly. */
const CHECK_INTERVAL_MS = 5000;

interface QuizInboxContextType {
  drafts: QuizDraft[];
  acceptDraft: (id: string) => Promise<void>;
  discardDraft: (id: string) => Promise<void>;
}

const QuizInboxContext = createContext<QuizInboxContextType | undefined>(undefined);

export const questionCount = (draft: QuizDraft): string => {
  const count = draft.quiz.questions.length;
  return `${count} ${count === 1 ? 'question' : 'questions'}`;
};

export const QuizInboxProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const [drafts, setDrafts] = useState<QuizDraft[]>([]);
  const announcedIds = useRef(new Set<string>());

  const refresh = useCallback(async () => {
    try {
      const res = await invoke<SuccessApiResponse<QuizDraft[]>>('get_quiz_inbox');
      const next = res.data;

      next
        .filter((draft) => !announcedIds.current.has(draft.id))
        .forEach((draft) => {
          announcedIds.current.add(draft.id);
          notifications.show({
            title: 'New quiz to review',
            message: `${draft.quiz.title} (${questionCount(draft)}) is waiting on the Quizzes page.`,
            color: 'teal',
          });
        });

      // Keep the same array when nothing changed, so regular checks do not re-render the app
      setDrafts((prev) =>
        prev.length === next.length && prev.every((draft, i) => draft.id === next[i].id) ? prev : next
      );
    } catch (err) {
      console.warn('Failed to check the quiz inbox:', err);
    }
  }, []);

  useEffect(() => {
    refresh();
    const intervalId = window.setInterval(refresh, CHECK_INTERVAL_MS);
    window.addEventListener('focus', refresh);
    return () => {
      clearInterval(intervalId);
      window.removeEventListener('focus', refresh);
    };
  }, [refresh]);

  const acceptDraft = useCallback(
    async (id: string) => {
      await invoke<SuccessApiResponse<QuizWithQuestions>>('accept_quiz_draft', { id });
      await refresh();
    },
    [refresh]
  );

  const discardDraft = useCallback(
    async (id: string) => {
      await invoke<SuccessApiResponse<string>>('discard_quiz_draft', { id });
      await refresh();
    },
    [refresh]
  );

  return (
    <QuizInboxContext.Provider value={{ drafts, acceptDraft, discardDraft }}>{children}</QuizInboxContext.Provider>
  );
};

export const useQuizInbox = (): QuizInboxContextType => {
  const context = useContext(QuizInboxContext);
  if (!context) {
    throw new Error('useQuizInbox must be used within a QuizInboxProvider');
  }
  return context;
};
