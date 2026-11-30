import { expect, test } from 'vitest';
import { parseRuntimeConfig } from '#lib/config/runtime-config.js';
import { ECHO_PUSH_GATEWAY, echoRuntimeConfig, withEchoPush } from './push.js';

const sable = {
  defaultHomeserver: 0,
  pushNotificationDetails: {
    pushNotifyUrl: 'https://sygnal.sable.moe/_matrix/push/v1/notify',
    vapidPublicKey: 'vapid',
    webPushAppID: 'moe.sable.app.sygnal',
    nativePushAppID: 'moe.sable.client.android',
    iosPushAppID: 'moe.sable.app',
  },
};

test("each echo build pushes through echo's gateway under its own bundle ID", () => {
  for (const identifier of ['dev.tbird.echo', 'dev.tbird.echo.dev']) {
    const push = parseRuntimeConfig(withEchoPush(sable, identifier)).push;
    expect(push?.pushNotifyUrl).toBe(ECHO_PUSH_GATEWAY);
    expect(push?.iosPushAppID).toBe(identifier);
    // The rest stays Sable's, so the details still parse as a complete set.
    expect(push?.vapidPublicKey).toBe('vapid');
    expect(push?.webPushAppID).toBe('moe.sable.app.sygnal');
  }
});

test("other apps and configs without push details keep Sable's config", () => {
  for (const identifier of ['moe.sable.app', 'dev.tbird.echoes', '']) {
    expect(withEchoPush(sable, identifier)).toBe(sable);
  }
  const noPush = { defaultHomeserver: 0 };
  expect(withEchoPush(noPush, 'dev.tbird.echo.dev')).toBe(noPush);
  expect(withEchoPush(null, 'dev.tbird.echo.dev')).toBeNull();
});

test('outside a Tauri app the hook changes nothing', async () => {
  expect(await echoRuntimeConfig(sable)).toBe(sable);
});
