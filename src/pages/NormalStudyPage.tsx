import { invoke } from '@tauri-apps/api/core';
import {
  Container, Stack, Title, Text, Button, Group, Card, Divider, Progress, Tooltip, Box,
} from '@mantine/core';
import { useEffect, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import {
  IconEye, IconCircleCheckFilled, IconBoltFilled, IconReload, IconAlertCircle, IconArrowLeft,
} from '@tabler/icons-react';
import { SuccessApiResponse } from '../types/successApiResponse';
import { NormalCard, NormalQueuesResponse } from '../types/normalDeck';
import { Congratulations } from '../components/common/Congratulations';
import { MathText, MathHtml } from '../components/common/MathText';
import styles from './NormalStudyPage.module.css';

enum CardAnswer {
  Again = 'Again',
  Hard = 'Hard',
  Good = 'Good',
  Easy = 'Easy',
}

interface CurrentCardState {
  index: number;
  card: NormalCard | null;
  completed: boolean;
}

export default function NormalStudyPage() {
  const { deckId } = useParams<{ deckId: string }>();
  const navigate = useNavigate();

  const [cards, setCards] = useState<NormalCard[]>([]);
  const [deckName, setDeckName] = useState<string>('');
  const [showAnswer, setShowAnswer] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [currentCardState, setCurrentCardState] = useState<CurrentCardState>({
    index: 0,
    card: null,
    completed: false,
  });

  useEffect(() => {
    if (deckId) {
      invoke<SuccessApiResponse<{ name: string }>>('get_normal_deck', { id: Number(deckId) })
        .then((res) => { if (res.success) setDeckName(res.data.name || ''); })
        .catch(() => {});
    }
  }, [deckId]);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      if (!showAnswer && e.code === 'Space') {
        e.preventDefault();
        setShowAnswer(true);
      } else if (showAnswer) {
        if (e.key === '1') handleAnswer(CardAnswer.Again);
        else if (e.key === '2') handleAnswer(CardAnswer.Hard);
        else if (e.key === '3') handleAnswer(CardAnswer.Good);
        else if (e.key === '4') handleAnswer(CardAnswer.Easy);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [showAnswer, currentCardState]);

  useEffect(() => {
    const fetchCards = async () => {
      try {
        const res = await invoke<SuccessApiResponse<NormalQueuesResponse>>(
          'get_normal_queues_for_today',
          { deckId: Number(deckId) }
        );
        if (res.success && res.data.cards.length > 0) {
          setCards(res.data.cards);
          setCurrentCardState({ index: 0, card: res.data.cards[0], completed: false });
        } else {
          setCurrentCardState({ index: 0, card: null, completed: true });
        }
      } catch (e) {
        setError('Failed to fetch cards. Please try again.');
      }
    };
    fetchCards();
  }, [deckId]);

  const handleAnswer = async (answer: CardAnswer) => {
    if (!currentCardState.card) return;
    try {
      await invoke('answer_normal_card', {
        id: currentCardState.card.id,
        answer,
      });

      if (answer === CardAnswer.Again) {
        const updated = [...cards];
        const current = updated.splice(currentCardState.index, 1)[0];
        updated.push(current);
        setCards(updated);
        const nextIndex = currentCardState.index < updated.length ? currentCardState.index : 0;
        setCurrentCardState({ index: nextIndex, card: updated[nextIndex], completed: false });
      } else {
        const isLast = currentCardState.index >= cards.length - 1;
        setCurrentCardState({
          index: isLast ? currentCardState.index : currentCardState.index + 1,
          card: isLast ? currentCardState.card : cards[currentCardState.index + 1],
          completed: isLast,
        });
      }

      setShowAnswer(false);
    } catch (e) {
      setError('Failed to submit answer. Please try again.');
    }
  };

  if (error) {
    return (
      <Container size="md" py="xl">
        <Stack align="center">
          <IconAlertCircle size={48} color="red" />
          <Text c="red">{error}</Text>
          <Button variant="default" onClick={() => navigate(-1)}>Go Back</Button>
        </Stack>
      </Container>
    );
  }

  if (currentCardState.completed || !currentCardState.card) {
    return (
      <Congratulations
        title="Well done!"
        message="You've completed your study session for today."
        buttonText="Back to Deck"
        onReset={() => navigate(`/normal-deck/${deckId}`)}
      />
    );
  }

  const card = currentCardState.card;
  const progress = ((currentCardState.index + 1) / (cards.length || 1)) * 100;

  return (
    <Container size="md" py="xl">
      <Stack>
        <Group justify="space-between" align="center" mb="xs">
          <Title order={2}>
            {deckName ? `${deckName} — ` : ''}Card {currentCardState.index + 1} of {cards.length}
          </Title>
          <Button
            variant="subtle"
            leftSection={<IconArrowLeft size={16} />}
            onClick={() => navigate(`/normal-deck/${deckId}`)}
          >
            Back to Deck
          </Button>
        </Group>

        <Progress value={progress} radius="md" size="sm" color="brand" mb={16} />

        <Card withBorder shadow="sm" radius="md" p="lg">
          <Stack gap="xs">
            <Text size="xs" fw={700} c="dimmed" style={{ alignSelf: 'flex-start' }}>
              QUESTION
            </Text>
            <Text size="xl" fw={700} lh={1.5} style={{ whiteSpace: 'pre-wrap' }}>
              <MathText text={card.front} />
            </Text>

            <Divider my="xs" />

            {showAnswer ? (
              <>
                <Text size="xs" fw={700} c="dimmed" style={{ alignSelf: 'flex-start' }}>
                  ANSWER
                </Text>
                <Box>
                  <MathHtml
                    html={card.back}
                    style={{
                      fontSize: 15,
                      lineHeight: 1.6,
                      whiteSpace: 'pre-wrap',
                    }}
                    className={styles.cardBackContent}
                  />
                </Box>
                <Group justify="center" mt="md" gap="sm">
                  <Tooltip label="Press 1" withArrow>
                    <Button variant="outline" color="red" leftSection={<IconReload size={18} />} onClick={() => handleAnswer(CardAnswer.Again)}>
                      Again
                    </Button>
                  </Tooltip>
                  <Tooltip label="Press 2" withArrow>
                    <Button variant="outline" color="orange" leftSection={<IconEye size={18} />} onClick={() => handleAnswer(CardAnswer.Hard)}>
                      Hard
                    </Button>
                  </Tooltip>
                  <Tooltip label="Press 3" withArrow>
                    <Button variant="outline" color="teal" leftSection={<IconCircleCheckFilled size={18} />} onClick={() => handleAnswer(CardAnswer.Good)}>
                      Good
                    </Button>
                  </Tooltip>
                  <Tooltip label="Press 4" withArrow>
                    <Button variant="outline" color="blue" leftSection={<IconBoltFilled size={18} />} onClick={() => handleAnswer(CardAnswer.Easy)}>
                      Easy
                    </Button>
                  </Tooltip>
                </Group>
              </>
            ) : (
              <Stack align="center" gap="xs" mt="md">
                <Button
                  size="lg"
                  variant="filled"
                  color="brand"
                  leftSection={<IconEye size={20} />}
                  onClick={() => setShowAnswer(true)}
                >
                  Show Answer
                </Button>
                <Text size="xs" c="dimmed">Press Space to reveal</Text>
              </Stack>
            )}
          </Stack>
        </Card>
      </Stack>
    </Container>
  );
}
