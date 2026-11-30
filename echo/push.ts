// echo's push gateway for its iPhone app. Sable's config.json points native push at Sable's
// Sygnal (sygnal.sable.moe) under Sable's iOS app ID (moe.sable.app), which can't reach an
// echo build: APNs only accepts pushes signed for the app's own bundle ID. echo runs its own
// Sygnal, configured with one APNs app per bundle ID (dev.tbird.echo.dev on the APNs sandbox,
// dev.tbird.echo on production), so the pusher's app ID is simply the running build's bundle ID.
//
// Sable's runtimeConfig (src/lib/config/runtime-config.ts) passes the raw config.json through
// echoRuntimeConfig before parsing it. Only an echo build on iOS is changed; desktop, web and
// Sable's own builds keep config.json as it is.

import { isTauri } from '@tauri-apps/api/core';

export const ECHO_PUSH_GATEWAY = 'https://echopg.tbird.dev/_matrix/push/v1/notify';

const ECHO_IDENTIFIER = 'dev.tbird.echo';

function isEchoIdentifier(identifier: string): boolean {
  return identifier === ECHO_IDENTIFIER || identifier.startsWith(`${ECHO_IDENTIFIER}.`);
}

/** config.json with echo's gateway and this build's app ID for iOS push, or unchanged when
    `identifier` isn't an echo build's. */
export function withEchoPush(raw: unknown, identifier: string): unknown {
  if (!isEchoIdentifier(identifier)) return raw;
  if (typeof raw !== 'object' || raw === null) return raw;

  const source = raw as Record<string, unknown>;
  const details = source.pushNotificationDetails;
  if (typeof details !== 'object' || details === null) return raw;

  return {
    ...source,
    pushNotificationDetails: {
      ...details,
      pushNotifyUrl: ECHO_PUSH_GATEWAY,
      iosPushAppID: identifier,
    },
  };
}

async function iosIdentifier(): Promise<string | null> {
  if (!isTauri()) return null;
  const { type } = await import('@tauri-apps/plugin-os');
  if (type() !== 'ios') return null;
  const { getIdentifier } = await import('@tauri-apps/api/app');
  return getIdentifier();
}

/** Sable's hook: the raw config.json, retargeted at echo's gateway in an echo iOS build. */
export async function echoRuntimeConfig(raw: unknown): Promise<unknown> {
  try {
    const identifier = await iosIdentifier();
    return identifier ? withEchoPush(raw, identifier) : raw;
  } catch (error: unknown) {
    console.debug('[echo push] keeping config.json push details', error);
    return raw;
  }
}
