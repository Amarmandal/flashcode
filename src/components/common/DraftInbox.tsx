import { ReactNode, useState } from 'react';
import { Alert, Badge, Box, Button, Card, Divider, Group, Modal, Stack, Text } from '@mantine/core';
import { IconAlertCircle, IconInbox } from '@tabler/icons-react';
import { errorMessage } from '../../services/errorMessage';
import { Draft } from '../../types/inbox';

interface ReviewFooter {
  addLabel: string;
  /** Closes the review when it succeeds; shows the error and stays open when it fails. */
  onAdd: () => Promise<void>;
  disabled?: boolean;
}

interface DraftInboxProps<T> {
  drafts: Draft<T>[];
  /** How to refer to one draft, e.g. "this quiz" */
  subject: string;
  describe: (content: T) => { title: string; summary: string };
  onDiscard: (id: string) => Promise<void>;
  /** Renders the content to review, ending with the footer. */
  children: (draft: Draft<T>, renderFooter: (footer: ReviewFooter) => ReactNode) => ReactNode;
}

/** Content sent by AI apps. Nothing is saved until the user adds it here. */
export const DraftInbox = <T,>({ drafts, subject, describe, onDiscard, children }: DraftInboxProps<T>) => {
  const [reviewing, setReviewing] = useState<Draft<T> | null>(null);
  const [isOpen, setIsOpen] = useState(false);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const openReview = (draft: Draft<T>) => {
    setReviewing(draft);
    setConfirmDiscard(false);
    setError(null);
    setIsOpen(true);
  };

  const closeReview = () => {
    if (!isSaving) setIsOpen(false);
  };

  const run = async (action: () => Promise<void>, fallback: string) => {
    setIsSaving(true);
    setError(null);
    try {
      await action();
      setIsOpen(false);
    } catch (err) {
      setError(errorMessage(err, fallback));
    } finally {
      setIsSaving(false);
    }
  };

  const renderFooter = (draft: Draft<T>, { addLabel, onAdd, disabled }: ReviewFooter) => (
    <>
      <Divider />

      {error && (
        <Alert color="red" variant="light" icon={<IconAlertCircle size={16} />}>
          {error}
        </Alert>
      )}

      {confirmDiscard ? (
        <Group justify="space-between">
          <Text size="sm">Discard {subject}? You can&apos;t undo this.</Text>
          <Group gap="sm">
            <Button variant="default" onClick={() => setConfirmDiscard(false)} disabled={isSaving}>
              Keep
            </Button>
            <Button
              color="red"
              onClick={() => run(() => onDiscard(draft.id), `Failed to discard ${subject}`)}
              loading={isSaving}
            >
              Discard
            </Button>
          </Group>
        </Group>
      ) : (
        <Group justify="flex-end" gap="sm">
          <Button variant="subtle" color="red" onClick={() => setConfirmDiscard(true)} disabled={isSaving}>
            Discard
          </Button>
          <Button onClick={() => run(onAdd, `Failed to add ${subject}`)} loading={isSaving} disabled={disabled}>
            {addLabel}
          </Button>
        </Group>
      )}
    </>
  );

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
            {drafts.map((draft) => {
              const { title, summary } = describe(draft.content);
              return (
                <Group key={draft.id} justify="space-between" wrap="nowrap">
                  <Box miw={0}>
                    <Text fw={500} truncate>
                      {title}
                    </Text>
                    <Text size="sm" c="dimmed">
                      {summary} &bull; Received {new Date(draft.receivedAt).toLocaleString()}
                    </Text>
                  </Box>
                  <Button variant="light" onClick={() => openReview(draft)}>
                    Review
                  </Button>
                </Group>
              );
            })}
          </Stack>
        </Card>
      )}

      <Modal
        opened={isOpen}
        onClose={closeReview}
        title={reviewing && describe(reviewing.content).title}
        size="lg"
        // Content can hold very long words; code blocks scroll on their own
        style={{ overflowWrap: 'anywhere' }}
      >
        {reviewing && (
          <Stack key={reviewing.id} gap="lg">
            {children(reviewing, (footer) => renderFooter(reviewing, footer))}
          </Stack>
        )}
      </Modal>
    </>
  );
};
