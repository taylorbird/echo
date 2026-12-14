<!-- echo: "Send feedback" on the profile page (the profile tab in the phone's
     bottom bar), under Sable's Settings button in AccountManager.svelte (one-line
     hook). It opens a sheet with the same routes as Settings → echo → Feedback
     (FeedbackSettings.svelte): TestFlight's screenshot feedback, email, or a
     GitHub issue. The links have target="_blank", so the app's link handler
     opens them outside echo. -->
<script lang="ts">
  import ChatCircleTextIcon from 'phosphor-svelte/lib/ChatCircleTextIcon';
  import BottomSheet from '#lib/ui/primitives/BottomSheet.svelte';
  import Button from '#lib/ui/primitives/Button.svelte';
  import LinkButton from '#lib/ui/primitives/LinkButton.svelte';
  import { FEEDBACK_HINT, FEEDBACK_ISSUE_URL, FEEDBACK_MAIL_URL } from '../feedback.js';
  import { echoActive } from '../active.js';

  let open = $state(false);
</script>

{#if echoActive()}
  <Button variant="secondary" block onclick={() => (open = true)}
    ><ChatCircleTextIcon aria-hidden="true" />Send feedback</Button
  >

  <BottomSheet bind:open label="Send feedback" closeLabel="Close">
    <div class="echo-feedback-sheet">
      <h2>Send feedback</h2>
      <p>{FEEDBACK_HINT}</p>
      <div class="echo-feedback-sheet-links">
        <LinkButton href={FEEDBACK_MAIL_URL} target="_blank" rel="noopener noreferrer" block>
          Email
        </LinkButton>
        <LinkButton href={FEEDBACK_ISSUE_URL} target="_blank" rel="noopener noreferrer" block>
          GitHub issue
        </LinkButton>
      </div>
    </div>
  </BottomSheet>
{/if}

<style>
  .echo-feedback-sheet {
    display: grid;
    gap: var(--space-400);
    padding: 0 var(--space-400);
  }

  .echo-feedback-sheet h2 {
    font-size: var(--font-size-heading);
    margin: 0;
  }

  .echo-feedback-sheet p {
    margin: 0;
  }

  .echo-feedback-sheet-links {
    display: grid;
    gap: var(--space-200);
  }
</style>
