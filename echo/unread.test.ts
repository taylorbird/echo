import { afterEach, expect, test, vi } from 'vitest';
import { echoCountedOnRail } from './unread.js';

const active = vi.hoisted(() => ({ on: true }));
vi.mock('./active.js', () => ({ echoActive: () => active.on }));

afterEach(() => {
  active.on = true;
});

test('a replaced room adds nothing to a rail tile, as the list leaves it out', () => {
  expect(echoCountedOnRail({ is_tombstoned: true })).toBe(false);
  expect(echoCountedOnRail({ is_tombstoned: false })).toBe(true);
});

test("with echo off, Sable's tiles keep counting every room", () => {
  active.on = false;
  expect(echoCountedOnRail({ is_tombstoned: true })).toBe(true);
});
