import React from 'react';
import { Box, Group, Stack, Text } from '@mantine/core';
import { notifications } from '@mantine/notifications';
import { IconCheck } from '@tabler/icons-react';
import { questionCount, useInbox } from '../../context/InboxContext';
import { DraftInbox } from '../common/DraftInbox';
import { MathText } from '../common/MathText';

interface QuizInboxProps {
  onQuizAdded: () => void;
}

export const QuizInbox: React.FC<QuizInboxProps> = ({ onQuizAdded }) => {
  const { quizzes, acceptQuiz, discardQuiz } = useInbox();

  return (
    <DraftInbox
      drafts={quizzes}
      subject="this quiz"
      describe={(quiz) => ({ title: quiz.title, summary: questionCount(quiz) })}
      onDiscard={discardQuiz}
    >
      {({ id, content: quiz }, renderFooter) => (
        <>
          <Text size="sm" c="dimmed">
            Check the {questionCount(quiz)} and the marked answers. You can edit the quiz after adding it.
          </Text>

          {quiz.questions.map((question, index) => (
            <Stack key={index} gap="xs">
              <Text fw={600} style={{ whiteSpace: 'pre-wrap' }}>
                {index + 1}. <MathText text={question.questionText} />
              </Text>
              {question.questionType === 'multiple-choice' && (
                <Text size="xs" c="dimmed">
                  More than one answer can be correct
                </Text>
              )}
              {question.options.map((option) => (
                <Group key={option.optionId} gap="xs" wrap="nowrap" align="flex-start">
                  <Box w={18} flex="none" pt={2} lh={0} c="teal">
                    {option.isCorrect && <IconCheck size={16} aria-label="Correct answer" />}
                  </Box>
                  <Text size="sm" fw={option.isCorrect ? 600 : 400} style={{ whiteSpace: 'pre-wrap' }}>
                    <MathText text={option.optionText} />
                  </Text>
                </Group>
              ))}
            </Stack>
          ))}

          {renderFooter({
            addLabel: 'Add quiz',
            onAdd: async () => {
              await acceptQuiz(id);
              notifications.show({ title: 'Quiz added', message: quiz.title, color: 'teal' });
              onQuizAdded();
            },
          })}
        </>
      )}
    </DraftInbox>
  );
};
