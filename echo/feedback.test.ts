import { expect, test, vi } from 'vitest';

import {
  FEEDBACK_ENDPOINT,
  FEEDBACK_ISSUE_URL,
  FEEDBACK_MAIL_URL,
  FEEDBACK_MAX_MESSAGE,
  FeedbackError,
  sendFeedback,
} from './feedback.js';
import { ECHO_SETTINGS, echoSettingsCategories } from './settings-category.js';
import { echoCategoryPanels, echoFeedbackSettings } from './settings.js';

// echo's layer is on, as echo/init.ts leaves it in the app (echo/active.ts).
vi.mock('./active.js', () => ({ echoActive: () => true, sableTest: () => false }));

function answering(status: number, body: unknown): ReturnType<typeof vi.fn<typeof fetch>> {
  return vi.fn<typeof fetch>(() => Promise.resolve(Response.json(body, { status })));
}

test('the fallbacks are an email to the feedback address and a new GitHub issue', () => {
  expect(FEEDBACK_MAIL_URL).toBe('mailto:echofeedback@tbird.dev');
  expect(new URL(FEEDBACK_ISSUE_URL).href).toBe('https://github.com/taylorbird/echo/issues/new');
});

test('"Send feedback" is in echo\'s own category, on every platform', () => {
  expect(echoCategoryPanels).toContain(echoFeedbackSettings);
  const category = echoSettingsCategories.find((entry) => entry.id === ECHO_SETTINGS);
  expect(category?.sections.map((section) => section.id)).toContain(echoFeedbackSettings.section);
  expect(echoFeedbackSettings.when?.()).toBe(true);
});

test('posts the feedback with its details and returns the new issue', async () => {
  const fetchImpl = answering(201, {
    issue: { number: 26, url: 'https://github.com/taylorbird/echo/issues/26' },
  });
  const sent = await sendFeedback(
    'bug',
    '  It broke  ',
    { version: '1.8.0', platform: 'ios' },
    fetchImpl
  );
  expect(sent).toEqual({ number: 26, url: 'https://github.com/taylorbird/echo/issues/26' });
  const [url, init] = fetchImpl.mock.calls[0] ?? [];
  expect(url).toBe(FEEDBACK_ENDPOINT);
  expect(init?.method).toBe('POST');
  const body = init?.body;
  expect(typeof body).toBe('string');
  expect(JSON.parse(body as string)).toEqual({
    kind: 'bug',
    message: 'It broke',
    version: '1.8.0',
    platform: 'ios',
  });
});

test('refuses an empty or over-long message without sending', async () => {
  const fetchImpl = answering(201, {});
  await expect(sendFeedback('idea', '   ', {}, fetchImpl)).rejects.toThrow(
    'Write something first.'
  );
  await expect(
    sendFeedback('idea', 'x'.repeat(FEEDBACK_MAX_MESSAGE + 1), {}, fetchImpl)
  ).rejects.toBeInstanceOf(FeedbackError);
  expect(fetchImpl).not.toHaveBeenCalled();
});

test('explains failures in plain words', async () => {
  await expect(
    sendFeedback('bug', 'x', {}, () => Promise.reject(new TypeError('offline')))
  ).rejects.toThrow("Couldn't reach the feedback service");
  await expect(
    sendFeedback('bug', 'x', {}, answering(429, { error: 'slow down' }))
  ).rejects.toThrow("That's a lot of feedback at once");
  await expect(
    sendFeedback('bug', 'x', {}, answering(400, { error: 'message is required' }))
  ).rejects.toThrow('The feedback service said: message is required.');
  await expect(
    sendFeedback('bug', 'x', {}, answering(500, { error: 'internal error' }))
  ).rejects.toThrow('The feedback service had a problem');
});
