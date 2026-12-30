<!-- echo: whether the empty pane shows your homeserver's page
     (echo/server-info.svelte.ts), in Settings → echo (echo/settings.ts).
     Desktop only, like the pane. Kept on this device, not in Sable's synced
     preferences. -->
<script lang="ts">
  import SettingsRow from '#lib/ui/primitives/SettingsRow.svelte';
  import Switch from '#lib/ui/primitives/Switch.svelte';
  import '#lib/ui/primitives/settings-row.css';
  import { echoServerInfo } from '../server-info.svelte.js';

  const SHOW = 'Show your server’s page';
</script>

<section class="settings-form">
  <ul class="settings-rows">
    <SettingsRow
      id="echo-server-info"
      title={SHOW}
      description="When no room is open, show the news and links your homeserver publishes, if it has any."
      control="echo-server-info-switch"
    >
      <Switch
        id="echo-server-info-switch"
        label={SHOW}
        checked={echoServerInfo.show}
        onCheckedChange={(checked: boolean) => {
          echoServerInfo.setShow(checked);
        }}
      />
    </SettingsRow>
  </ul>
</section>
