<!-- echo's feedback form: what kind, a message, Send. It posts to echo's
     feedback service (echo/feedback.ts), which files a public GitHub issue and
     answers with its link, shown here once sent. Email and a hand-written
     GitHub issue stay as fallbacks below. Used in the profile page's sheet
     (ProfileFeedback.svelte) and in Settings → echo → Feedback. -->
<script lang="ts">
  import Alert from '#lib/ui/primitives/Alert.svelte';
  import Button from '#lib/ui/primitives/Button.svelte';
  import FormField from '#lib/ui/primitives/FormField.svelte';
  import LinkButton from '#lib/ui/primitives/LinkButton.svelte';
  import OptionCards from '#lib/ui/primitives/OptionCards.svelte';
  import type { OptionCard } from '#lib/ui/primitives/option-card.js';
  import TextArea from '#lib/ui/primitives/TextArea.svelte';
  import {
    FEEDBACK_ISSUE_URL,
    FEEDBACK_MAIL_URL,
    FEEDBACK_MAX_MESSAGE,
    FEEDBACK_PUBLIC_NOTE,
    FeedbackError,
    feedbackDetails,
    sendFeedback,
    type FeedbackKind,
    type SentFeedback,
  } from '../feedback.js';

  interface Props {
    /** Distinguishes the field's id when two forms are on one page. */
    idPrefix?: string;
  }

  let { idPrefix = 'echo-feedback' }: Props = $props();

  const kinds: OptionCard<FeedbackKind>[] = [
    { value: 'bug', label: 'Something’s wrong' },
    { value: 'idea', label: 'An idea' },
    { value: 'other', label: 'Something else' },
  ];

  let kind = $state<FeedbackKind>('bug');
  let message = $state('');
  let sending = $state(false);
  let error = $state<string | null>(null);
  let sent = $state<SentFeedback | null>(null);

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (sending) return;
    sending = true;
    error = null;
    try {
      sent = await sendFeedback(kind, message, await feedbackDetails());
      message = '';
    } catch (failure) {
      error =
        failure instanceof FeedbackError
          ? failure.message
          : 'Something went wrong. Try again, or send it by email.';
    } finally {
      sending = false;
    }
  }

  function another(): void {
    sent = null;
    kind = 'bug';
  }
</script>

<div class="echo-feedback-form">
  {#if sent}
    <Alert variant="success" role="status">Thanks! It’s filed as issue {sent.number}.</Alert>
    <div class="echo-feedback-row">
      <LinkButton href={sent.url} target="_blank" rel="noopener noreferrer" size="small">
        See it on GitHub
      </LinkButton>
      <Button variant="ghost" size="small" onclick={another}>Send another</Button>
    </div>
  {:else}
    <form onsubmit={(event) => void submit(event)}>
      <OptionCards
        label="What kind of feedback"
        options={kinds}
        value={kind}
        disabled={sending}
        onSelect={(value) => (kind = value)}
      />
      <FormField fieldId={`${idPrefix}-message`} label="Your feedback">
        <TextArea
          id={`${idPrefix}-message`}
          bind:value={message}
          disabled={sending}
          maxlength={FEEDBACK_MAX_MESSAGE}
          placeholder="What happened, or what would you like?"
        />
      </FormField>
      <p class="echo-feedback-note">{FEEDBACK_PUBLIC_NOTE}</p>
      {#if error}<Alert variant="critical" role="alert">{error}</Alert>{/if}
      <Button
        type="submit"
        variant="primary"
        block
        loading={sending}
        disabled={message.trim() === ''}
      >
        Send
      </Button>
    </form>
  {/if}
  <div class="echo-feedback-row echo-feedback-fallbacks">
    <span>Or</span>
    <LinkButton
      href={FEEDBACK_MAIL_URL}
      target="_blank"
      rel="noopener noreferrer"
      size="small"
      variant="ghost"
    >
      email it
    </LinkButton>
    <LinkButton
      href={FEEDBACK_ISSUE_URL}
      target="_blank"
      rel="noopener noreferrer"
      size="small"
      variant="ghost"
    >
      open an issue yourself
    </LinkButton>
  </div>
</div>

<style>
  .echo-feedback-form,
  .echo-feedback-form form {
    display: grid;
    gap: var(--space-400);
  }

  .echo-feedback-note {
    font-size: var(--font-size-small);
    margin: 0;
    opacity: 0.8;
  }

  .echo-feedback-row {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-200);
  }

  .echo-feedback-fallbacks {
    font-size: var(--font-size-small);
    opacity: 0.8;
  }
</style>
