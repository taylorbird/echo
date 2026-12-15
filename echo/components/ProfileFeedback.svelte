<!-- echo: "Send feedback" on the profile page (the profile tab in the phone's
     bottom bar), under Sable's Settings button in AccountManager.svelte (one-line
     hook). It opens a sheet with echo's feedback form (FeedbackForm.svelte). -->
<script lang="ts">
  import ChatCircleTextIcon from 'phosphor-svelte/lib/ChatCircleTextIcon';
  import BottomSheet from '#lib/ui/primitives/BottomSheet.svelte';
  import Button from '#lib/ui/primitives/Button.svelte';
  import { echoActive } from '../active.js';
  import FeedbackForm from './FeedbackForm.svelte';

  let open = $state(false);
</script>

{#if echoActive()}
  <Button variant="secondary" block onclick={() => (open = true)}
    ><ChatCircleTextIcon aria-hidden="true" />Send feedback</Button
  >

  <BottomSheet bind:open label="Send feedback" closeLabel="Close">
    <div class="echo-feedback-sheet">
      <h2>Send feedback</h2>
      {#if open}<FeedbackForm idPrefix="echo-profile-feedback" />{/if}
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
</style>
