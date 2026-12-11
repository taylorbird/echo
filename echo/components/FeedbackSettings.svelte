<!-- echo: "Send feedback" in Settings → echo (echo/settings.ts), on every
     platform. The links have target="_blank", so the app's link handler opens
     them outside echo: the mail app and the browser
     (src/lib/platform/external-links.ts in Tauri, the window-open handler in
     Electron). -->
<script lang="ts">
  import LinkButton from '#lib/ui/primitives/LinkButton.svelte';
  import SettingsRow from '#lib/ui/primitives/SettingsRow.svelte';
  import '#lib/ui/primitives/settings-row.css';
  import { FEEDBACK_ISSUE_URL, FEEDBACK_MAIL_URL } from '../feedback.js';
</script>

<section class="settings-form">
  <ul class="settings-rows">
    <SettingsRow
      id="echo-send-feedback"
      title="Send feedback"
      description="On iPhone, the quickest way is to take a screenshot in echo and choose Share Beta Feedback. Or email it, or open an issue on GitHub."
    >
      <div class="echo-feedback-links">
        <LinkButton href={FEEDBACK_MAIL_URL} target="_blank" rel="noopener noreferrer" size="small">
          Email
        </LinkButton>
        <LinkButton
          href={FEEDBACK_ISSUE_URL}
          target="_blank"
          rel="noopener noreferrer"
          size="small"
        >
          GitHub issue
        </LinkButton>
      </div>
    </SettingsRow>
  </ul>
</section>

<style>
  .echo-feedback-links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-200);
  }
</style>
