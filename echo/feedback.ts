// Where feedback about echo goes: Settings → echo → Feedback
// (components/FeedbackSettings.svelte). On iPhone, TestFlight's own feedback
// (a screenshot, then "Share Beta Feedback") needs nothing from echo.

/** echo's public feedback address. */
export const FEEDBACK_EMAIL = 'echofeedback@tbird.dev';

/** An email to that address. */
export const FEEDBACK_MAIL_URL = `mailto:${FEEDBACK_EMAIL}`;

/** A new issue on echo's GitHub repository. */
export const FEEDBACK_ISSUE_URL = 'https://github.com/taylorbird/echo/issues/new';

/** What the feedback panel and the profile's feedback sheet say. */
export const FEEDBACK_HINT =
  'On iPhone, the quickest way is to take a screenshot in echo and choose Share Beta Feedback. Or email it, or open an issue on GitHub.';
