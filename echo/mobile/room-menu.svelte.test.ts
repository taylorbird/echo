// @vitest-environment happy-dom
import { render, screen } from '@testing-library/svelte';
import { userEvent } from '@testing-library/user-event';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { RoomListItemView } from '#src/generated/protocol';
import type { CoreClient } from '#lib/core/client.svelte.js';
import { createCoreStub } from '#lib/core/__mocks__/context.js';
import RoomMenuHarness from './RoomMenuHarness.test.svelte';

const markRead = vi.fn(() => Promise.resolve(null));
const markUnread = vi.fn(() => Promise.resolve(null));
const leave = vi.fn(() => Promise.resolve(null));

function open(overrides: Partial<RoomListItemView> = {}): void {
  const room = {
    room_id: '!room',
    canonical_alias: null,
    name: 'General',
    topic: null,
    avatar_url: null,
    is_direct: false,
    direct_targets: [],
    join_rule: 'invite',
    tags: [],
    state: 'joined',
    encrypted: null,
    is_tombstoned: false,
    call_participants: [],
    screen_sharers: [],
    room_kind: 'text',
    space_children: [],
    unread: 0,
    notifying: 0,
    highlight: 0,
    marked_unread: false,
    notification: { room: null, default: 'mentions' },
    latest_event: { event_id: '$latest' },
    ...overrides,
  } as unknown as RoomListItemView;
  const core = createCoreStub({
    rpc: {
      timeline: { markRead, markUnread },
      rooms: { leave },
      notifications: { settings: vi.fn().mockResolvedValue({ room: null, default: 'mentions' }) },
    },
  }) as unknown as CoreClient;
  render(RoomMenuHarness, { core, room });
}

// A phone: no media query for the desktop layout matches.
beforeEach(() => {
  vi.spyOn(window, 'matchMedia').mockImplementation(
    (media) =>
      ({
        media,
        matches: false,
        addEventListener: () => {},
        removeEventListener: () => {},
      }) as unknown as MediaQueryList
  );
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

test('offers only the short menu, under the room name', async () => {
  open();
  await screen.findByText('General');
  expect(screen.getAllByRole('menuitem').map((item) => item.textContent.trim())).toEqual([
    'Mark as unread',
    'Notifications',
    'Settings',
    'Leave room',
  ]);
});

test('marks a read room unread', async () => {
  open();
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Mark as unread' }));
  await vi.waitFor(() => {
    expect(markUnread).toHaveBeenCalledWith({ room_id: '!room', read_marker: null });
  });
});

test('marks a room read when it only has a notification', async () => {
  open({ notifying: 1 });
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Mark as read' }));
  await vi.waitFor(() => {
    expect(markRead).toHaveBeenCalledWith(expect.objectContaining({ room_id: '!room' }));
  });
});

test('asks before leaving', async () => {
  open();
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Leave room' }));
  const confirm = await screen.findByRole('button', { name: 'Leave' });
  expect(leave).not.toHaveBeenCalled();
  await userEvent.click(confirm);
  await vi.waitFor(() => {
    expect(leave).toHaveBeenCalledWith({ room_id: '!room' });
  });
});
