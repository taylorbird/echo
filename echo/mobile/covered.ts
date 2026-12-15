// Whether the phone's room list covers the open room. Going back from a room on
// a phone only opens the list over it (Sable's backToRoomList sets
// `page.state.mobileDrawer` to 'open', the state PhoneShell.svelte shows the
// list from): the room stays mounted underneath, so its timeline kept sending
// read receipts for messages that arrived while you looked at the list, and the
// room you had just left lost its unread.
//
// Sable's TimelineList.svelte stops reading while this is true (one-line hook,
// passing `page.state.mobileDrawer`). On desktop the drawer state is never set;
// with echo off, Sable keeps its own behaviour.

import { echoActive } from '../active.js';

/** Whether a room's timeline is under the phone's room list. */
export function roomCovered(drawer: 'open' | 'closed' | undefined, echo: boolean): boolean {
  return echo && drawer === 'open';
}

/** Sable's hook: a room under the phone's list must not mark messages read. */
export function echoRoomCovered(drawer: 'open' | 'closed' | undefined): boolean {
  return roomCovered(drawer, echoActive());
}
