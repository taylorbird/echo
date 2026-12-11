import { expect, test } from 'vitest';
import { roomCovered } from './covered.js';

test('the room is covered while the phone list is open over it', () => {
  expect(roomCovered('open', true)).toBe(true);
});

test('the room is read normally when the list is closed or was never opened', () => {
  expect(roomCovered('closed', true)).toBe(false);
  expect(roomCovered(undefined, true)).toBe(false);
});

test("Sable's own layout keeps its behaviour with echo off", () => {
  expect(roomCovered('open', false)).toBe(false);
});
