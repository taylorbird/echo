<script lang="ts">
  import { untrack } from 'svelte';
  import type { RoomListItemView } from '#src/generated/protocol';
  import type { CoreClient } from '#lib/core/client.svelte.js';
  import { provideCoreClient } from '#lib/core/context.js';
  import { provideRoomList, RoomList } from '#lib/rooms/room-list.svelte.js';
  import RoomMenu from './RoomMenu.svelte';

  interface Props {
    core: CoreClient;
    room: RoomListItemView;
  }

  let { core, room }: Props = $props();
  const roomList = untrack(() => new RoomList(core));
  roomList.rooms = untrack(() => [room]);
  provideCoreClient(untrack(() => core));
  provideRoomList(roomList);
  let open = $state(true);
</script>

<RoomMenu {room} bind:open />
