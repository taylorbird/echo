import { expect, test, vi } from 'vitest';

import { FEEDBACK_ISSUE_URL, FEEDBACK_MAIL_URL } from './feedback.js';
import { ECHO_SETTINGS, echoSettingsCategories } from './settings-category.js';
import { echoCategoryPanels, echoFeedbackSettings } from './settings.js';

// echo's layer is on, as echo/init.ts leaves it in the app (echo/active.ts).
vi.mock('./active.js', () => ({ echoActive: () => true, sableTest: () => false }));

test('the links are an email to the feedback address and a new GitHub issue', () => {
  expect(FEEDBACK_MAIL_URL).toBe('mailto:echofeedback@tbird.dev');
  expect(new URL(FEEDBACK_ISSUE_URL).href).toBe('https://github.com/taylorbird/echo/issues/new');
});

test('"Send feedback" is in echo\'s own category, on every platform', () => {
  expect(echoCategoryPanels).toContain(echoFeedbackSettings);
  const category = echoSettingsCategories.find((entry) => entry.id === ECHO_SETTINGS);
  expect(category?.sections.map((section) => section.id)).toContain(echoFeedbackSettings.section);
  expect(echoFeedbackSettings.when?.()).toBe(true);
});
