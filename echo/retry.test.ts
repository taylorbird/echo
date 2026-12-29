// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

import { startEcho } from './active.js';
import { echoRetry } from './retry.js';

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  startEcho();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  delete document.documentElement.dataset.echo;
});

it('loads after a passing failure', async () => {
  const load = vi.fn().mockRejectedValueOnce(new Error('locked')).mockResolvedValue('messages');
  const loading = echoRetry(load, () => true);
  await vi.runAllTimersAsync();
  await expect(loading).resolves.toBe('messages');
  expect(load).toHaveBeenCalledTimes(2);
});

it('gives up with the error once it keeps failing', async () => {
  const load = vi.fn().mockRejectedValue(new Error('offline'));
  const loading = expect(echoRetry(load, () => true)).rejects.toThrow('offline');
  await vi.runAllTimersAsync();
  await loading;
  expect(load).toHaveBeenCalledTimes(3);
});

it('does not try again for a room you have left', async () => {
  let current = true;
  const load = vi.fn().mockRejectedValue(new Error('locked'));
  const loading = expect(echoRetry(load, () => current)).rejects.toThrow('locked');
  await vi.advanceTimersByTimeAsync(100);
  current = false;
  await vi.runAllTimersAsync();
  await loading;
  expect(load).toHaveBeenCalledOnce();
});
