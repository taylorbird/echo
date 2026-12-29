<!-- A long press on a room in the phone's list (RoomListScreen.svelte): mark it
     read or unread, its notifications, its settings, or leave it. Shorter than
     Sable's room menu (RoomOptionsMenu.svelte) by the user's choice, and built
     from the same parts, which are bottom sheets on a phone. The rest of
     Sable's menu is on the desktop. -->
<script lang="ts">
  import type { RoomListItemView } from '#src/generated/protocol';
  import ChecksIcon from 'phosphor-svelte/lib/ChecksIcon';
  import CircleDashedIcon from 'phosphor-svelte/lib/CircleDashedIcon';
  import GearIcon from 'phosphor-svelte/lib/GearIcon';
  import IconContext from 'phosphor-svelte/lib/IconContext';
  import SignOutIcon from 'phosphor-svelte/lib/SignOutIcon';
  import { useCoreClient } from '#lib/core/context.js';
  import LeaveRoomDialog from '#lib/features/room/LeaveRoomDialog.svelte';
  import RoomNotificationSubmenu from '#lib/features/room/RoomNotificationSubmenu.svelte';
  import RoomSettingsDialog from '#lib/features/room/settings/RoomSettingsDialog.svelte';
  import { markRoomsRead, markRoomUnread } from '#lib/features/sidebar/nav-rooms.js';
  import { i18n } from '#lib/i18n.js';
  import { roomLabel } from '#lib/rooms/room-list.svelte.js';
  import { readReceiptIsPrivate } from '#lib/settings/preferences.svelte.js';
  import ActionMenu from '#lib/ui/primitives/ActionMenu.svelte';
  import ActionMenuItem from '#lib/ui/primitives/ActionMenuItem.svelte';
  import ActionMenuSeparator from '#lib/ui/primitives/ActionMenuSeparator.svelte';

  interface Props {
    /** The pressed room, live from the room list; null once it's gone. */
    room: RoomListItemView | null;
    open: boolean;
  }

  let { room, open = $bindable() }: Props = $props();
  const core = useCoreClient();

  let dialog = $state<'settings' | 'leave' | null>(null);
  let unread = $derived(
    room !== null &&
      (room.unread > 0 || room.notifying > 0 || room.highlight > 0 || room.marked_unread)
  );

  function closeDialog(next: boolean): void {
    if (!next) dialog = null;
  }
</script>

{#if room}
  <ActionMenu bind:open label={i18n.t('room.menuLabel')}>
    <p class="echo-m-menu-title">{roomLabel(room)}</p>
    <IconContext values={{ 'aria-hidden': 'true' }}>
      {#if unread}
        <ActionMenuItem
          onSelect={() => {
            markRoomsRead([room], core.rpc.timeline, readReceiptIsPrivate());
          }}
        >
          <ChecksIcon />
          {i18n.t('common.markAsRead')}
        </ActionMenuItem>
      {:else}
        <ActionMenuItem
          onSelect={() => {
            markRoomUnread(room.room_id, core.rpc.timeline);
          }}
        >
          <CircleDashedIcon />
          {i18n.t('room.menuMarkUnread')}
        </ActionMenuItem>
      {/if}
      <RoomNotificationSubmenu roomId={room.room_id} active={open} />
      <ActionMenuItem
        onSelect={() => {
          dialog = 'settings';
        }}
      >
        <GearIcon />
        {i18n.t('room.menuSettings')}
      </ActionMenuItem>
      <ActionMenuSeparator />
      <ActionMenuItem
        destructive
        onSelect={() => {
          dialog = 'leave';
        }}
      >
        <SignOutIcon />
        {i18n.t('room.menuLeave')}
      </ActionMenuItem>
    </IconContext>
  </ActionMenu>
{/if}

<RoomSettingsDialog
  open={room !== null && dialog === 'settings'}
  {room}
  onOpenChange={closeDialog}
/>
<LeaveRoomDialog open={room !== null && dialog === 'leave'} {room} onOpenChange={closeDialog} />
