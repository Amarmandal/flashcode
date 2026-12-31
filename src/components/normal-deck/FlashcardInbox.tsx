import React, { ReactNode, useMemo, useState } from 'react';
import { Box, Checkbox, Group, Paper, Select, Stack, Text, TextInput } from '@mantine/core';
import { notifications } from '@mantine/notifications';
import { cardCount, useInbox } from '../../context/InboxContext';
import { Flashcard, FlashcardSet, DeckChoice } from '../../types/inbox';
import { NormalDeck } from '../../types/normalDeck';
import { cardFrontText, cardTextToHtml } from '../../utils/cardText';
import { DraftInbox } from '../common/DraftInbox';
import { MathText } from '../common/MathText';
import { CardBack } from './CardBack';

const NEW_DECK = 'new';

interface FlashcardReviewProps {
  set: FlashcardSet;
  decks: NormalDeck[];
  footer: (deck: DeckChoice, cards: Flashcard[], canAdd: boolean) => ReactNode;
}

const FlashcardReview: React.FC<FlashcardReviewProps> = ({ set, decks, footer }) => {
  const [deckId, setDeckId] = useState<string>(() => {
    const suggested = set.deckName.trim().toLowerCase();
    const match = decks.find((deck) => deck.name.trim().toLowerCase() === suggested);
    return match ? String(match.id) : NEW_DECK;
  });
  const [newName, setNewName] = useState(set.deckName);
  const [leftOut, setLeftOut] = useState<number[]>([]);

  // The preview uses exactly what will be saved
  const cards = useMemo(
    () => set.cards.map(({ front, back }) => ({ front: cardFrontText(front), back: cardTextToHtml(back) })),
    [set]
  );
  const kept = cards.filter((_, index) => !leftOut.includes(index));

  const toggle = (index: number) =>
    setLeftOut((prev) => (prev.includes(index) ? prev.filter((i) => i !== index) : [...prev, index]));

  return (
    <>
      <Stack gap="sm">
        <Select
          label="Add to deck"
          data={[
            { value: NEW_DECK, label: 'New deck' },
            ...decks.map((deck) => ({ value: String(deck.id), label: deck.name })),
          ]}
          value={deckId}
          onChange={(value) => value && setDeckId(value)}
          allowDeselect={false}
        />
        {deckId === NEW_DECK && (
          <TextInput
            label="New deck name"
            value={newName}
            onChange={(event) => setNewName(event.currentTarget.value)}
            error={newName.trim() ? undefined : 'Enter a deck name'}
          />
        )}
      </Stack>

      <Text size="sm" c="dimmed">
        Untick any card you don&apos;t want. Cards can&apos;t be edited after you add them.
      </Text>

      <Stack gap="sm">
        {cards.map((card, index) => {
          const isKept = !leftOut.includes(index);
          return (
            <Paper key={index} withBorder p="md" radius="md">
              <Group align="flex-start" gap="sm" wrap="nowrap">
                <Checkbox
                  checked={isKept}
                  onChange={() => toggle(index)}
                  aria-label={`Add card ${index + 1}`}
                  mt={2}
                />
                <Box flex={1} miw={0} opacity={isKept ? 1 : 0.5}>
                  <Text fw={600} mb="xs" style={{ whiteSpace: 'pre-wrap' }}>
                    <MathText text={card.front} />
                  </Text>
                  <CardBack html={card.back} />
                </Box>
              </Group>
            </Paper>
          );
        })}
      </Stack>

      {footer(
        deckId === NEW_DECK ? { new: newName.trim() } : { existing: Number(deckId) },
        kept,
        kept.length > 0 && (deckId !== NEW_DECK || newName.trim().length > 0)
      )}
    </>
  );
};

interface FlashcardInboxProps {
  decks: NormalDeck[];
  onCardsAdded: () => void;
}

export const FlashcardInbox: React.FC<FlashcardInboxProps> = ({ decks, onCardsAdded }) => {
  const { flashcards, acceptFlashcards, discardFlashcards } = useInbox();

  return (
    <DraftInbox
      drafts={flashcards}
      subject="these flashcards"
      describe={(set) => ({ title: set.deckName, summary: cardCount(set.cards.length) })}
      onDiscard={discardFlashcards}
    >
      {({ id, content }, renderFooter) => (
        <FlashcardReview
          set={content}
          decks={decks}
          footer={(deck, cards, canAdd) =>
            renderFooter({
              addLabel: `Add ${cardCount(cards.length)}`,
              disabled: !canAdd,
              onAdd: async () => {
                const { deckName, added, skipped } = await acceptFlashcards(id, deck, cards);
                notifications.show({
                  title: 'Flashcards added',
                  message:
                    `${cardCount(added)} added to ${deckName}.` +
                    (skipped > 0 ? ` ${skipped} skipped because they were already there.` : ''),
                  color: 'teal',
                });
                onCardsAdded();
              },
            })
          }
        />
      )}
    </DraftInbox>
  );
};
