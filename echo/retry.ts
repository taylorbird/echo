// Opening a room or loading older messages can fail for a moment on the phone:
// the app has just come back and its connections are gone, or the notification
// extension holds a store the room needs. Sable shows "Unable to load messages"
// at the first failure and drops the error. echo tries again first, and logs
// each error. Hooked into src/lib/rooms/timeline.svelte.ts.

import { echoActive } from './active.js';

const RETRY_MS = [500, 1_500];

/** Runs `load`, and again after a short wait if it fails while `current` holds. */
export function echoRetry<T>(load: () => Promise<T>, current: () => boolean): Promise<T> {
  return echoActive() ? retry(load, current) : load();
}

async function retry<T>(load: () => Promise<T>, current: () => boolean): Promise<T> {
  for (let attempt = 0; ; attempt += 1) {
    try {
      return await load();
    } catch (error) {
      if (!current()) throw error;
      console.warn(`[echo timeline] messages not loaded (attempt ${attempt + 1})`, error);
      if (attempt >= RETRY_MS.length) throw error;
      await new Promise((resolve) => setTimeout(resolve, RETRY_MS[attempt]));
      if (!current()) throw error;
    }
  }
}
