import React, { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Alert, Group, Paper, Stack, Tabs, Text, ThemeIcon } from '@mantine/core';
import { CodeHighlight } from '@mantine/code-highlight';
import { IconAlertCircle, IconPlugConnected } from '@tabler/icons-react';
import { errorMessage } from '../../services/errorMessage';
import { SuccessApiResponse } from '../../types/successApiResponse';

interface SetupStep {
  text: string;
  code?: string;
  language?: string;
}

interface AiApp {
  id: string;
  label: string;
  steps: SetupStep[];
}

const copyButtonStyles = {
  root: { position: 'relative' },
  copy: { position: 'absolute', top: 10, right: 10, left: 'auto' },
} as const;

/** Every app starts the same helper; only the place to register it differs. */
const getAiApps = (path: string): AiApp[] => {
  const command = `"${path}" --mcp`;
  const config: SetupStep = {
    text: 'Paste this and save. If the file already lists other servers, add only the "flashcode" part next to them.',
    code: JSON.stringify({ mcpServers: { flashcode: { command: path, args: ['--mcp'] } } }, null, 2),
    language: 'json',
  };

  return [
    {
      id: 'claude',
      label: 'Claude',
      steps: [
        { text: 'In the Claude desktop app, open Settings → Developer → Edit Config.' },
        config,
        { text: 'Quit and reopen Claude.' },
      ],
    },
    {
      id: 'chatgpt',
      label: 'ChatGPT',
      steps: [
        { text: 'In the ChatGPT desktop app, open Settings → MCP servers → Add server.' },
        { text: 'Name it flashcode, choose STDIO, and use this as the command:', code: path, language: 'bash' },
        { text: 'Add this as the only argument, then save and restart:', code: '--mcp', language: 'bash' },
      ],
    },
    {
      id: 'antigravity',
      label: 'Antigravity',
      steps: [
        { text: 'Open Plugins → Installed. Next to MCP Servers, click Copy Config File Path, then open that file.' },
        config,
        { text: 'Restart Antigravity and start a new conversation.' },
      ],
    },
    {
      id: 'terminal',
      label: 'Terminal',
      steps: [
        { text: 'Claude Code', code: `claude mcp add --scope user flashcode -- ${command}`, language: 'bash' },
        { text: 'Codex', code: `codex mcp add flashcode -- ${command}`, language: 'bash' },
        { text: 'Antigravity CLI', code: `agy mcp add flashcode -- ${command}`, language: 'bash' },
      ],
    },
    {
      id: 'other',
      label: 'Other apps',
      steps: [
        { text: 'Any app that can run a local (stdio) MCP server works. Most accept this configuration.' },
        config,
      ],
    },
  ];
};

/** Shows how to connect an AI app, using the path of the Flashcode that is running. */
export const ConnectAiSection: React.FC = () => {
  const [path, setPath] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<SuccessApiResponse<string>>('get_mcp_command_path')
      .then((res) => setPath(res.data))
      .catch((err: unknown) => setError(errorMessage(err, 'Failed to find the Flashcode program')));
  }, []);

  const apps = path ? getAiApps(path) : [];

  return (
    <Paper p="lg" withBorder radius="md">
      <Stack gap="md">
        <Group gap="xs">
          <ThemeIcon size="sm" variant="light" color="teal">
            <IconPlugConnected size={14} />
          </ThemeIcon>
          <Text size="sm" fw={600}>
            Connect an AI app
          </Text>
        </Group>

        <Text size="xs" c="dimmed">
          Set this up once, then ask your AI app to make a quiz, flashcards or code cards and add them to Flashcode.
          They wait on the Quizzes, Flashcards or Code decks page until you review them. The AI app can only send new content; it can&apos;t read or
          change anything in Flashcode.
        </Text>

        {error && (
          <Alert color="red" variant="light" icon={<IconAlertCircle size={16} />}>
            {error}
          </Alert>
        )}

        {apps.length > 0 && (
          <Tabs defaultValue={apps[0].id}>
            <Tabs.List>
              {apps.map((app) => (
                <Tabs.Tab key={app.id} value={app.id}>
                  {app.label}
                </Tabs.Tab>
              ))}
            </Tabs.List>
            {apps.map((app) => (
              <Tabs.Panel key={app.id} value={app.id} pt="md">
                <Stack gap="md">
                  {app.steps.map((step) => (
                    <Stack key={step.text} gap={6}>
                      <Text size="xs" fw={500}>
                        {step.text}
                      </Text>
                      {step.code && (
                        <CodeHighlight
                          code={step.code}
                          language={step.language ?? 'bash'}
                          copyLabel="Copy"
                          styles={copyButtonStyles}
                        />
                      )}
                    </Stack>
                  ))}
                </Stack>
              </Tabs.Panel>
            ))}
          </Tabs>
        )}
      </Stack>
    </Paper>
  );
};
