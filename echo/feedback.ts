// Feedback about echo. The form (components/FeedbackForm.svelte, on the
// profile page and in Settings → echo → Feedback) posts to echo's feedback
// service, which files it as a public issue on echo's GitHub repository and
// answers with the issue's link. Email and a hand-written GitHub issue stay as
// fallbacks; on iPhone, TestFlight's own screenshot feedback needs nothing from
// echo.

import { collectSystemInfo } from '#lib/platform/diagnostics.js';

/** echo's feedback service (a separate project): POST JSON, get the new issue back. */
export const FEEDBACK_ENDPOINT = 'https://feedback.tbird.dev/v1/echo';

/** echo's public feedback address. */
export const FEEDBACK_EMAIL = 'echofeedback@tbird.dev';

/** An email to that address. */
export const FEEDBACK_MAIL_URL = `mailto:${FEEDBACK_EMAIL}`;

/** A new issue on echo's GitHub repository. */
export const FEEDBACK_ISSUE_URL = 'https://github.com/taylorbird/echo/issues/new';

/** The form says this before anyone sends: the report becomes a public issue. */
export const FEEDBACK_PUBLIC_NOTE =
  'Your message is posted publicly on GitHub. Leave out names, accounts and anything private.';

export const FEEDBACK_KINDS = ['bug', 'idea', 'other'] as const;
export type FeedbackKind = (typeof FEEDBACK_KINDS)[number];

/** The service's limit on a message. */
export const FEEDBACK_MAX_MESSAGE = 5000;

export interface FeedbackDetails {
  version?: string;
  platform?: string;
  device?: string;
}

export interface SentFeedback {
  number: number;
  url: string;
}

/** Why a send failed, in words for the person who pressed Send. */
export class FeedbackError extends Error {}

const FIELD_LIMIT = 100;

function field(value: string): string | undefined {
  const trimmed = value.trim();
  return trimmed === '' ? undefined : trimmed.slice(0, FIELD_LIMIT);
}

/** The app version and platform to send along, as far as this build can tell. */
export async function feedbackDetails(): Promise<FeedbackDetails> {
  try {
    const info = await collectSystemInfo();
    return {
      version: field(info.appVersion),
      platform: field(info.platform),
      device: field(info.osVersion),
    };
  } catch {
    return {};
  }
}

/** Posts feedback to echo's service; resolves to the new issue, or throws FeedbackError. */
export async function sendFeedback(
  kind: FeedbackKind,
  message: string,
  details: FeedbackDetails,
  fetchImpl: typeof fetch = fetch
): Promise<SentFeedback> {
  const text = message.trim();
  if (text === '') throw new FeedbackError('Write something first.');
  if (text.length > FEEDBACK_MAX_MESSAGE) {
    throw new FeedbackError(`Keep it under ${String(FEEDBACK_MAX_MESSAGE)} characters.`);
  }

  let response: Response;
  try {
    response = await fetchImpl(FEEDBACK_ENDPOINT, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ kind, message: text, ...details }),
      signal: AbortSignal.timeout(20_000),
    });
  } catch {
    throw new FeedbackError("Couldn't reach the feedback service. Try again, or send it by email.");
  }

  if (response.status === 429) {
    throw new FeedbackError("That's a lot of feedback at once. Try again in a while.");
  }
  const body = (await response.json().catch(() => null)) as {
    issue?: SentFeedback;
    error?: string;
  } | null;
  if (!response.ok || !body?.issue) {
    throw new FeedbackError(
      body?.error && response.status === 400
        ? `The feedback service said: ${body.error}.`
        : 'The feedback service had a problem. Try again, or send it by email.'
    );
  }
  return body.issue;
}
