<!-- echo's room list on a phone (PhoneShell.svelte's first screen). The rows are
     echo's (echo/design/SPEC.md §4.3–4.4): a round avatar, the name with its
     kind glyph and the time, a "Sender: text" line in the sender's colour, and
     the desktop's badge ring (components/RoomRing.svelte). A long press opens
     the room's menu (RoomMenu.svelte).

     Where to look works as on the desktop: a place, Home or a space, picked
     from the desktop rail's places (SpaceTiles.svelte). By default they are in
     the space drawer (SpaceDrawer.svelte), opened from the place button by the
     title or a swipe from the left edge. With "Spaces along the top"
     (layout.svelte.ts) they are a strip under the title instead, the two one
     header on the rail's ground cut off from the list by a hard rule; the
     swipe still opens the drawer. The drawer carries the open place's band
     with the rail's sub-filters (PlaceBand.svelte); the list follows the
     picked one (lists.ts): All chats is Rooms over Direct messages, Recent one
     list, newest first throughout. Sable's own bottom bar
     (UserQuickTools) stays below for the app-level pages: search, inbox,
     account. Data, unread counts, invites and navigation are Sable's. Styles:
     echo/styles/mobile.css. -->
<script lang="ts">
  import type { RoomListItemView } from '#src/generated/protocol';
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import GlobeIcon from 'phosphor-svelte/lib/GlobeIcon';
  import HouseIcon from 'phosphor-svelte/lib/HouseIcon';
  import NotePencilIcon from 'phosphor-svelte/lib/NotePencilIcon';
  import XIcon from 'phosphor-svelte/lib/XIcon';
  import { useCoreClient } from '#lib/core/context.js';
  import { goToPage } from '#lib/features/room/room-navigation.js';
  import { isDeclining } from '#lib/rooms/invites.svelte.js';
  import { dismissedInvites } from '#lib/rooms/dismissed-invites.svelte.js';
  import { roomSectionPath } from '#lib/rooms/permalink.js';
  import {
    roomAvatarUrl,
    roomLabel,
    roomPathParam,
    useRoomList,
  } from '#lib/rooms/room-list.svelte.js';
  import { hasUnread, type UnreadCount } from '#lib/rooms/unread.js';
  import { i18n } from '#lib/i18n.js';
  import { PeerProfiles } from '#lib/features/sidebar/peer-profiles.svelte.js';
  import { isActiveSpace, spaceDescendantRooms } from '#lib/features/sidebar/nav-rooms.js';
  import RoomInvites from '#lib/features/sidebar/RoomInvites.svelte';
  import Avatar from '#lib/ui/primitives/Avatar.svelte';
  import RoomIcon from '#lib/ui/primitives/RoomIcon.svelte';
  import TypingDots from '#lib/ui/primitives/TypingDots.svelte';
  import UnreadBadge from '#lib/ui/primitives/UnreadBadge.svelte';
  import { longPress, mouseContextMenu } from '#lib/ui/long-press.svelte.js';
  import { whenVisible } from '#lib/ui/when-visible.js';
  import EchoRoomPreview from '../components/RoomPreview.svelte';
  import EchoRoomRing from '../components/RoomRing.svelte';
  import { spacePeople } from '../space-dms.js';
  import { FILTERS } from './filters.js';
  import { filterSections, inSomeSpace } from './lists.js';
  import { phoneLayout } from './layout.svelte.js';
  import RoomMenu from './RoomMenu.svelte';
  import { readPlace, samePlace, writePlace, type Filter, type Place } from './place.js';
  import SpaceDrawer from './SpaceDrawer.svelte';
  import SpaceTiles from './SpaceTiles.svelte';
  import { listTime } from './time.js';

  const core = useCoreClient();
  const roomList = useRoomList();
  const profiles = new PeerProfiles(core);

  let place = $state<Place>(readPlace());
  let filter = $state<Filter>('all');

  let chats = $derived(
    roomList.rooms.filter(
      (room) => room.state === 'joined' && !room.is_tombstoned && room.room_kind !== 'space'
    )
  );
  let spaces = $derived(roomList.rooms.filter(isActiveSpace));
  let spaceId = $derived(place.kind === 'space' ? place.spaceId : null);
  let space = $derived(spaces.find((room) => room.room_id === spaceId));

  // What the place lists (lists.ts). A space that's gone (left, or not
  // synced yet) shows Home.
  let inPlace = $derived.by(() => {
    if (place.kind === 'unspaced') {
      return chats.filter((room) => room.is_direct || !inSomeSpace(roomList.rooms, room.room_id));
    }
    if (place.kind !== 'space' || space === undefined) return chats;
    const inside = new Set(
      spaceDescendantRooms(roomList.rooms, place.spaceId).map((room) => room.room_id)
    );
    const people = spacePeople(core, space, roomList.rooms);
    const own = core.session?.user_id;
    return chats.filter(
      (room) =>
        inside.has(room.room_id) ||
        (room.is_direct &&
          room.direct_targets.some((target) => target !== own && people.has(target)))
    );
  });

  let sections = $derived(
    filterSections(
      inPlace,
      filter,
      {
        mentions: 'Mentions',
        rooms: i18n.t('nav.rooms'),
        dms: i18n.t('common.directMessages'),
      },
      roomList.badgeUnreadFor
    )
  );
  let empty = $derived(sections.length === 0);

  let invites = $derived.by(() => {
    const pending = roomList.rooms.filter(
      (room) =>
        room.state === 'invited' &&
        !isDeclining(room.room_id) &&
        !dismissedInvites.has(room.room_id)
    );
    return place.kind === 'space' && space !== undefined
      ? pending.filter((room) =>
          new Set(space.space_children.map((child) => child.room_id)).has(room.room_id)
        )
      : pending;
  });

  let title = $derived(
    place.kind === 'space' && space !== undefined
      ? (space.name ?? i18n.t('nav.space'))
      : place.kind === 'unspaced'
        ? i18n.t('nav.unspaced')
        : i18n.t('nav.home')
  );

  // The filter bar under the header: the picked view and its glyph, unless it's All chats.
  let view = $derived(filter === 'all' ? undefined : FILTERS.find((f) => f.value === filter));

  // A new place starts at All chats, as on the desktop.
  function choose(next: Place): void {
    if (!samePlace(place, next)) filter = 'all';
    place = next;
    writePlace(next);
    drawerOpen = false;
  }

  function pickFilter(next: Filter): void {
    filter = next;
    drawerOpen = false;
  }

  function openRoom(room: RoomListItemView): void {
    drawerOpen = false;
    goToPage(href(room));
  }

  // The open place's tile in view: a space far along the strip, restored
  // from the last visit or picked in the drawer, would otherwise sit
  // off-screen with its pill.
  let strip = $state<HTMLElement | null>(null);
  $effect(() => {
    void place;
    strip
      ?.querySelector('.echo-m-tile[aria-current="page"]')
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  });

  function href(room: RoomListItemView): string {
    if (place.kind === 'unspaced') {
      return resolve('/(app)/rooms/[roomId]', { roomId: roomPathParam(room, roomList.rooms) });
    }
    if (place.kind === 'space' && space !== undefined) {
      return resolve('/(app)/space/[spaceId]/[roomId]', {
        spaceId: roomPathParam(space, roomList.rooms),
        roomId: roomPathParam(room, roomList.rooms),
      });
    }
    return roomSectionPath(roomList.rooms, room.room_id);
  }

  function open(event: MouseEvent, target: string): void {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
      return;
    event.preventDefault();
    goToPage(target);
  }

  // Sable's "New chat" form lives at /direct, behind its list on a phone.
  function newChat(): void {
    void goto(resolve('direct'), { state: { mobileDrawer: 'closed' } });
  }

  function peerOf(room: RoomListItemView): string | null {
    if (!room.is_direct || room.direct_targets.length !== 1) return null;
    return room.direct_targets[0];
  }

  function badgeLabel(counts: UnreadCount): string {
    if (counts.highlight > 0) return i18n.t('nav.unreadMentions', { count: counts.highlight });
    if (counts.unread > 0) return i18n.t('nav.unreadMessages', { count: counts.unread });
    return i18n.t('nav.markedUnread');
  }

  // A long press on a row opens its menu (RoomMenu.svelte).
  let menuRoomId = $state<string | null>(null);
  let menuOpen = $state(false);

  function openMenu(event: MouseEvent, room: RoomListItemView): void {
    event.preventDefault();
    gesture = null;
    pull = null;
    menuRoomId = room.room_id;
    menuOpen = true;
  }

  // The space drawer, and the swipe from the left edge that pulls it open. A
  // swipe that starts on the strip scrolls the strip instead.
  const EDGE = 28;
  // The glass header floats over the list; the list pads its top by this.
  let topHeight = $state(0);
  let drawerOpen = $state(false);
  let pull = $state<number | null>(null);
  let gesture: { x: number; y: number; horizontal: boolean | null } | null = null;

  function touchStart(event: TouchEvent): void {
    const touch = event.touches.item(0);
    if (drawerOpen || event.touches.length !== 1 || !touch || touch.clientX > EDGE) return;
    if (event.target instanceof Element && event.target.closest('.echo-m-strip')) return;
    gesture = { x: touch.clientX, y: touch.clientY, horizontal: null };
  }

  function touchMove(event: TouchEvent): void {
    const touch = event.touches.item(0);
    if (!gesture || !touch) return;
    const dx = touch.clientX - gesture.x;
    const dy = touch.clientY - gesture.y;
    gesture.horizontal ??=
      Math.abs(dx) > 6 || Math.abs(dy) > 6 ? Math.abs(dx) > Math.abs(dy) : null;
    if (gesture.horizontal === false) {
      gesture = null;
      pull = null;
      return;
    }
    if (gesture.horizontal) pull = Math.max(0, dx);
  }

  // Open once the swipe has pulled out a third of the panel's 5rem.
  function touchEnd(cancelled: boolean): void {
    const travelled = pull ?? 0;
    gesture = null;
    pull = null;
    if (!cancelled && travelled > 28) drawerOpen = true;
  }
</script>

<!-- The touch handlers are the swipe that opens the drawer; the place button or the strip is the accessible way to the same places. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="echo-m-rooms"
  style:--echo-m-top-h={`${String(topHeight)}px`}
  ontouchstart={touchStart}
  ontouchmove={touchMove}
  ontouchend={() => {
    touchEnd(false);
  }}
  ontouchcancel={() => {
    touchEnd(true);
  }}
>
  {#snippet heading()}
    <div class="echo-m-title">
      <h1>{title}</h1>
    </div>
  {/snippet}

  <!-- The picked view, on its own bar under the header (2026-11-19), with a
       way back to All chats; the header itself stays as All chats shows it. -->
  {#snippet filterBar()}
    {#if view}
      <div class="echo-m-filterbar">
        <view.icon aria-hidden="true" />
        <span>{view.label}</span>
        <button
          type="button"
          class="echo-m-filterbar-clear"
          aria-label="Show all chats"
          onclick={() => {
            filter = 'all';
          }}
        >
          <XIcon />
        </button>
      </div>
    {/if}
  {/snippet}

  {#snippet newChatButton()}
    <button
      type="button"
      class="echo-m-icon-button"
      aria-label={i18n.t('nav.newChat')}
      onclick={newChat}
    >
      <NotePencilIcon />
    </button>
  {/snippet}

  {#if phoneLayout.spacesOnTop}
    <div class="echo-m-rooms-top" bind:clientHeight={topHeight}>
      <header class="echo-m-rooms-header">
        {@render heading()}
        {@render newChatButton()}
      </header>
      <nav class="echo-m-strip" aria-label="Spaces" bind:this={strip}>
        <SpaceTiles {place} onChoose={choose} direction="row" idPrefix="echo-m-strip" />
      </nav>
      {@render filterBar()}
    </div>
  {:else}
    <div class="echo-m-rooms-top drawer-mode" bind:clientHeight={topHeight}>
      <header class="echo-m-rooms-header">
        <button
          type="button"
          class="echo-m-place-button"
          aria-label="Spaces"
          aria-expanded={drawerOpen}
          onclick={() => {
            drawerOpen = true;
          }}
        >
          {#if place.kind === 'space' && space !== undefined}
            <Avatar id={space.room_id} src={space.avatar_url} name={space.name} size="small" />
          {:else if place.kind === 'unspaced'}
            <GlobeIcon weight="fill" />
          {:else}
            <HouseIcon weight="fill" />
          {/if}
        </button>
        {@render heading()}
        {@render newChatButton()}
      </header>
      {@render filterBar()}
    </div>
  {/if}

  <div class="echo-m-scroll">
    <RoomInvites {invites} />
    {#if empty && invites.length === 0}
      <p class="echo-m-empty">
        {roomList.settled ? i18n.t('nav.chatsEmpty') : i18n.t('nav.roomsUnavailable')}
      </p>
    {/if}
    {#each sections as section (section.key)}
      {#if section.label !== null}<h2 class="echo-m-section">{section.label}</h2>{/if}
      <ul class="echo-m-room-list" aria-label={section.label ?? title}>
        {#each section.rows as room (room.room_id)}
          {@const target = href(room)}
          {@const counts = roomList.badgeUnreadFor(room)}
          {@const name = roomLabel(room)}
          {@const avatar = roomAvatarUrl(room)}
          {@const peer = peerOf(room)}
          {@const typing = roomList.typingUserIds(room.room_id).length > 0}
          {@const time = listTime(room.latest_event?.timestamp)}
          <li
            class={[
              'echo-m-room',
              {
                unread: hasUnread(counts),
                dm: room.is_direct,
                mention: counts.highlight > 0,
                notify: (counts.notifying ?? 0) > 0,
              },
            ]}
            {@attach peer === null
              ? undefined
              : whenVisible(() => {
                  profiles.request(peer);
                })}
            {@attach whenVisible(
              () => {
                roomList.warm(room.room_id);
              },
              '0px',
              300
            )}
          >
            <!-- eslint-disable svelte/no-navigation-without-resolve -- href() resolves the route itself -->
            <a
              class="echo-m-room-link"
              href={target}
              draggable="false"
              oncontextmenu={mouseContextMenu((event) => {
                openMenu(event, room);
              })}
              {@attach longPress({
                onPress: (event) => {
                  openMenu(event, room);
                },
              })}
              onclick={(event) => {
                open(event, target);
              }}
            >
              <!-- eslint-enable svelte/no-navigation-without-resolve -->
              <span class="echo-m-room-avatar">
                {#if avatar || room.is_direct}
                  <Avatar id={room.room_id} src={avatar} {name} size="medium" uniform />
                {:else}
                  <span class="avatar-root echo-m-glyph" aria-hidden="true">
                    <RoomIcon roomKind={room.room_kind} joinRule={room.join_rule} />
                  </span>
                {/if}
              </span>
              <span class="echo-m-room-text">
                <span class="echo-m-room-name">{name}</span>
                <EchoRoomPreview {room} {profiles} />
                {#if time}<time class="echo-m-room-time" datetime={time.iso}>{time.label}</time
                  >{/if}
                <span class="echo-m-room-status">
                  <EchoRoomRing {room} />
                  {#if typing}
                    <TypingDots />
                  {:else}
                    <UnreadBadge
                      {counts}
                      dm={room.is_direct}
                      role="img"
                      aria-label={badgeLabel(counts)}
                    />
                  {/if}
                </span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
    {/each}
  </div>
</div>

<SpaceDrawer
  open={drawerOpen}
  {pull}
  {place}
  onChoose={choose}
  onClose={() => {
    drawerOpen = false;
  }}
  {filter}
  onFilter={pickFilter}
  onOpenRoom={openRoom}
/>

<RoomMenu room={roomList.byId(menuRoomId) ?? null} bind:open={menuOpen} />
