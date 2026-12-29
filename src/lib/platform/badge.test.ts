import { describe, expect, it, vi } from 'vitest';

import { pickBadgeStrategy } from './badge.js';

describe('pickBadgeStrategy', () => {
  it('uses the Tauri window API on Windows and macOS', () => {
    expect(pickBadgeStrategy(true, 'windows', false)).toBe('tauri-window');
    expect(pickBadgeStrategy(true, 'macos', false)).toBe('tauri-window');
  });

  it('marks the tray icon on Linux, which has no window badge', () => {
    expect(pickBadgeStrategy(true, 'linux', false)).toBe('tauri-tray');
  });

  it('sets the icon badge on iOS and leaves Android to its notifications', () => {
    expect(pickBadgeStrategy(true, 'android', false)).toBe('none');
    expect(pickBadgeStrategy(true, 'ios', false)).toBe('tauri-ios');
  });

  it('falls back to the web Badging API outside Tauri when it exists', () => {
    expect(pickBadgeStrategy(false, '', true)).toBe('web-app-badge');
    expect(pickBadgeStrategy(false, '', false)).toBe('none');
  });
});

it('sets and clears the iOS badge', async () => {
  vi.resetModules();
  const invoke = vi.fn().mockResolvedValue(undefined);
  vi.doMock('@tauri-apps/api/core', () => ({ invoke, isTauri: () => true }));
  vi.doMock('@tauri-apps/plugin-os', () => ({ type: () => 'ios' }));
  const { setUnreadBadge } = await import('./badge.js');
  await setUnreadBadge(3);
  await setUnreadBadge(0);
  expect(invoke.mock.calls).toEqual([
    ['set_badge_count', { count: 3 }],
    ['set_badge_count', { count: 0 }],
  ]);
  vi.doUnmock('@tauri-apps/api/core');
  vi.doUnmock('@tauri-apps/plugin-os');
});
