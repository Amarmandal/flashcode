import React, { ReactNode, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Alert, Badge, Box, Center, Loader } from '@mantine/core';
import { CodeHighlight } from '@mantine/code-highlight';
import { IconAlertCircle } from '@tabler/icons-react';
import { LANGUAGES } from '../../assets/language-constants';
import { cardCount, useInbox } from '../../context/InboxContext';
import { errorMessage } from '../../services/errorMessage';
import { Deck, DeckWithCount } from '../../types/deck';
import { SuccessApiResponse } from '../../types/successApiResponse';
import { cardCode, cardFrontText } from '../../utils/cardText';
import { dedent } from '../../utils/code';
import { announceAddedCards, CardSetReview } from '../common/CardSetReview';
import { DraftInbox } from '../common/DraftInbox';

/** The page shows five decks at a time, but any of them can be chosen here. */
const ALL_DECKS = { page: 1, limit: 10000 };

const WithAllDecks: React.FC<{ children: (decks: Deck[]) => ReactNode }> = ({ children }) => {
  const [decks, setDecks] = useState<Deck[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<SuccessApiResponse<DeckWithCount[]>>('get_all_decks', { queryParams: ALL_DECKS })
      .then((res) => setDecks(res.data.map(({ deck }) => deck)))
      .catch((err: unknown) => setError(errorMessage(err, 'Failed to load your decks')));
  }, []);

  if (error) {
    return (
      <Alert color="red" variant="light" icon={<IconAlertCircle size={16} />}>
        {error}
      </Alert>
    );
  }
  if (!decks) {
    return (
      <Center py="xl">
        <Loader size="sm" />
      </Center>
    );
  }
  return children(decks);
};

interface CodeCardInboxProps {
  onCardsAdded: () => void;
}

export const CodeCardInbox: React.FC<CodeCardInboxProps> = ({ onCardsAdded }) => {
  const { codeCards, acceptCodeCards, discardCodeCards } = useInbox();

  return (
    <DraftInbox
      drafts={codeCards}
      subject="these code cards"
      describe={(set) => ({ title: set.deckName, summary: cardCount(set.cards.length) })}
      onDiscard={discardCodeCards}
    >
      {({ id, content }, renderFooter) => {
        // The preview shows exactly what will be saved
        const cards = content.cards.map(({ front, code, language }) => ({
          front: cardFrontText(front),
          code: cardCode(code),
          language,
        }));

        return (
          <WithAllDecks>
            {(decks) => (
              <CardSetReview
                suggestedDeck={content.deckName}
                decks={decks}
                hint="Untick any card you don't want. You can edit cards in the Card browser after adding them."
                cards={cards.map(({ front, code, language }) => ({
                  front,
                  back: (
                    <Box>
                      <Badge size="xs" variant="light" mb="xs">
                        {LANGUAGES.find(({ value }) => value === language)?.label ?? language}
                      </Badge>
                      <CodeHighlight code={dedent(code)} language={language} withCopyButton={false} />
                    </Box>
                  ),
                }))}
              >
                {(deck, kept, canAdd) =>
                  renderFooter({
                    addLabel: `Add ${cardCount(kept.length)}`,
                    disabled: !canAdd,
                    onAdd: async () => {
                      const added = await acceptCodeCards(id, deck, kept.map((index) => cards[index]));
                      announceAddedCards('Code cards added', added);
                      onCardsAdded();
                    },
                  })
                }
              </CardSetReview>
            )}
          </WithAllDecks>
        );
      }}
    </DraftInbox>
  );
};
