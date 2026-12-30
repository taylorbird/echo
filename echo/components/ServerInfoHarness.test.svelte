<script lang="ts">
  import { untrack } from 'svelte';
  import type { CoreClient } from '#lib/core/client.svelte.js';
  import { provideCoreClient } from '#lib/core/context.js';
  import { provideRoomList, RoomList } from '#lib/rooms/room-list.svelte.js';
  import ServerInfo from './ServerInfo.svelte';

  let { core }: { core: CoreClient } = $props();
  provideCoreClient(untrack(() => core));
  provideRoomList(untrack(() => new RoomList(core)));
</script>

<ServerInfo />
