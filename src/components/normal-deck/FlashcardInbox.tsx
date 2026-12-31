import React from 'react';
import { cardCount, useInbox } from '../../context/InboxContext';
import { NormalDeck } from '../../types/normalDeck';
import { cardFrontText, cardTextToHtml } from '../../utils/cardText';
import { announceAddedCards, CardSetReview } from '../common/CardSetReview';
import { DraftInbox } from '../common/DraftInbox';
import { MathText } from '../common/MathText';
import { CardBack } from './CardBack';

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
      {({ id, content }, renderFooter) => {
        // The preview shows exactly what will be saved
        const cards = content.cards.map((card) => ({
          front: cardFrontText(card.front),
          back: cardTextToHtml(card.back),
        }));

        return (
          <CardSetReview
            suggestedDeck={content.deckName}
            decks={decks}
            hint="Untick any card you don't want. Cards can't be edited after you add them."
            cards={cards.map(({ front, back }) => ({
              front: <MathText text={front} />,
              back: <CardBack html={back} />,
            }))}
          >
            {(deck, kept, canAdd) =>
              renderFooter({
                addLabel: `Add ${cardCount(kept.length)}`,
                disabled: !canAdd,
                onAdd: async () => {
                  const added = await acceptFlashcards(id, deck, kept.map((index) => cards[index]));
                  announceAddedCards('Flashcards added', added);
                  onCardsAdded();
                },
              })
            }
          </CardSetReview>
        );
      }}
    </DraftInbox>
  );
};
