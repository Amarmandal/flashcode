import React, { ReactNode, useState } from 'react';
import { Box, Checkbox, Group, Paper, Select, Stack, Text, TextInput } from '@mantine/core';
import { notifications } from '@mantine/notifications';
import { cardCount } from '../../context/InboxContext';
import { AddedCards, DeckChoice } from '../../types/inbox';

const NEW_DECK = 'new';

interface CardSetReviewProps {
  /** The AI app's suggestion; preselects the user's deck with the same name. */
  suggestedDeck: string;
  decks: { id: number | string; name: string }[];
  hint: string;
  /** One entry per card, in order. */
  cards: { front: ReactNode; back: ReactNode }[];
  /** `kept` holds the positions of the cards to add. */
  children: (deck: DeckChoice, kept: number[], canAdd: boolean) => ReactNode;
}

/** Lets the user pick a deck and leave out cards before anything is saved. */
export const CardSetReview: React.FC<CardSetReviewProps> = ({ suggestedDeck, decks, hint, cards, children }) => {
  const [deckId, setDeckId] = useState<string>(() => {
    const suggested = suggestedDeck.trim().toLowerCase();
    const match = decks.find((deck) => deck.name.trim().toLowerCase() === suggested);
    return match ? String(match.id) : NEW_DECK;
  });
  const [newName, setNewName] = useState(suggestedDeck);
  const [leftOut, setLeftOut] = useState<number[]>([]);

  const kept = cards.map((_, index) => index).filter((index) => !leftOut.includes(index));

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
        {hint}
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
                  <Text component="div" fw={600} mb="xs" style={{ whiteSpace: 'pre-wrap' }}>
                    {card.front}
                  </Text>
                  {card.back}
                </Box>
              </Group>
            </Paper>
          );
        })}
      </Stack>

      {children(
        deckId === NEW_DECK ? { new: newName.trim() } : { existing: Number(deckId) },
        kept,
        kept.length > 0 && (deckId !== NEW_DECK || newName.trim().length > 0)
      )}
    </>
  );
};

export const announceAddedCards = (title: string, { deckName, added, skipped }: AddedCards) =>
  notifications.show({
    title,
    message:
      `${cardCount(added)} added to ${deckName}.` +
      (skipped > 0 ? ` ${skipped} skipped because they were already there.` : ''),
    color: 'teal',
  });
