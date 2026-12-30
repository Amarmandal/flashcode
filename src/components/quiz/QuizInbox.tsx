import React, { useState } from 'react';
import { Alert, Badge, Box, Button, Card, Divider, Group, Modal, ScrollArea, Stack, Text } from '@mantine/core';
import { notifications } from '@mantine/notifications';
import { IconAlertCircle, IconCheck, IconInbox } from '@tabler/icons-react';
import { questionCount, useQuizInbox } from '../../context/QuizInboxContext';
import { errorMessage } from '../../services/errorMessage';
import { QuizDraft } from '../../types/quiz';
import { MathText } from '../common/MathText';

interface QuizInboxProps {
  onQuizAdded: () => void;
}

/** Quizzes sent by AI apps. Nothing is saved until the user adds it here. */
export const QuizInbox: React.FC<QuizInboxProps> = ({ onQuizAdded }) => {
  const { drafts, acceptDraft, discardDraft } = useQuizInbox();
  const [reviewing, setReviewing] = useState<QuizDraft | null>(null);
  const [isOpen, setIsOpen] = useState(false);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const openReview = (draft: QuizDraft) => {
    setReviewing(draft);
    setConfirmDiscard(false);
    setError(null);
    setIsOpen(true);
  };

  const closeReview = () => {
    if (!isSaving) setIsOpen(false);
  };

  const handleAdd = async (draft: QuizDraft) => {
    setIsSaving(true);
    setError(null);
    try {
      await acceptDraft(draft.id);
      setIsOpen(false);
      notifications.show({ title: 'Quiz added', message: draft.quiz.title, color: 'teal' });
      onQuizAdded();
    } catch (err) {
      setError(errorMessage(err, 'Failed to add the quiz'));
    } finally {
      setIsSaving(false);
    }
  };

  const handleDiscard = async (draft: QuizDraft) => {
    setIsSaving(true);
    setError(null);
    try {
      await discardDraft(draft.id);
      setIsOpen(false);
    } catch (err) {
      setError(errorMessage(err, 'Failed to discard the quiz'));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <>
      {drafts.length > 0 && (
        <Card padding="lg" radius="md" withBorder>
          <Stack gap="md">
            <Group gap="xs">
              <IconInbox size={18} />
              <Text fw={600}>Waiting for review</Text>
              <Badge variant="light" color="teal">
                {drafts.length}
              </Badge>
            </Group>
            {drafts.map((draft) => (
              <Group key={draft.id} justify="space-between" wrap="nowrap">
                <Box miw={0}>
                  <Text fw={500} truncate>
                    {draft.quiz.title}
                  </Text>
                  <Text size="sm" c="dimmed">
                    {questionCount(draft)} &bull; Received {new Date(draft.receivedAt).toLocaleString()}
                  </Text>
                </Box>
                <Button variant="light" onClick={() => openReview(draft)}>
                  Review
                </Button>
              </Group>
            ))}
          </Stack>
        </Card>
      )}

      <Modal
        opened={isOpen}
        onClose={closeReview}
        title={reviewing?.quiz.title}
        size="lg"
        scrollAreaComponent={ScrollArea.Autosize}
      >
        {reviewing && (
          <Stack gap="lg">
            <Text size="sm" c="dimmed">
              Check the {questionCount(reviewing)} and the marked answers. You can edit the quiz after adding it.
            </Text>

            {reviewing.quiz.questions.map((question, index) => (
              <Stack key={index} gap="xs">
                <Text fw={600}>
                  {index + 1}. <MathText text={question.questionText} />
                </Text>
                {question.questionType === 'multiple-choice' && (
                  <Text size="xs" c="dimmed">
                    More than one answer can be correct
                  </Text>
                )}
                {question.options.map((option) => (
                  <Group key={option.optionId} gap="xs" wrap="nowrap" align="flex-start">
                    <Box w={18} pt={2} lh={0} c="teal">
                      {option.isCorrect && <IconCheck size={16} aria-label="Correct answer" />}
                    </Box>
                    <Text size="sm" fw={option.isCorrect ? 600 : 400}>
                      <MathText text={option.optionText} />
                    </Text>
                  </Group>
                ))}
              </Stack>
            ))}

            <Divider />

            {error && (
              <Alert color="red" variant="light" icon={<IconAlertCircle size={16} />}>
                {error}
              </Alert>
            )}

            {confirmDiscard ? (
              <Group justify="space-between">
                <Text size="sm">Discard this quiz? You can&apos;t undo this.</Text>
                <Group gap="sm">
                  <Button variant="default" onClick={() => setConfirmDiscard(false)} disabled={isSaving}>
                    Keep
                  </Button>
                  <Button color="red" onClick={() => handleDiscard(reviewing)} loading={isSaving}>
                    Discard
                  </Button>
                </Group>
              </Group>
            ) : (
              <Group justify="flex-end" gap="sm">
                <Button variant="subtle" color="red" onClick={() => setConfirmDiscard(true)} disabled={isSaving}>
                  Discard
                </Button>
                <Button onClick={() => handleAdd(reviewing)} loading={isSaving}>
                  Add quiz
                </Button>
              </Group>
            )}
          </Stack>
        )}
      </Modal>
    </>
  );
};
