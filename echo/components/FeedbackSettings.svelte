<!-- echo: "Send feedback" in Settings → echo (echo/settings.ts), on every
     platform: echo's feedback form (FeedbackForm.svelte). The profile page has
     the same form in a sheet (ProfileFeedback.svelte). -->
<script lang="ts">
  import SettingsRow from '#lib/ui/primitives/SettingsRow.svelte';
  import '#lib/ui/primitives/settings-row.css';
  import FeedbackForm from './FeedbackForm.svelte';
</script>

<section class="settings-form">
  <ul class="settings-rows">
    <SettingsRow
      id="echo-send-feedback"
      title="Send feedback"
      description="Tell us what's wrong or what you'd like. On iPhone you can also take a screenshot in echo and choose Share Beta Feedback."
    >
      <FeedbackForm idPrefix="echo-settings-feedback" />
    </SettingsRow>
  </ul>
</section>
