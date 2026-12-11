// echo's OAuth sign-in redirect. Each echo build declares only its own scheme
// (com.github.taylorbird.echo, or .dev/.test/… for other builds), so an
// installed release, a dev build and Sable never take each other's sign-in.
// Sable's nativeRedirectUri (src/lib/auth/redirect.ts) asks here first; Sable's
// own builds have no echo scheme and keep Sable's moe.sable.next.
//
// - Electron: the preload passes the scheme in as `sableElectron.echoRedirectScheme`
//   (echo/electron/app.ts).
// - iPhone (Tauri): loadEchoIosScheme, run at startup from echo/init.ts, works it
//   out from the bundle ID. The Info.plist declares the same scheme
//   (echo/ios/prepare.mjs, plugins.deep-link in echo/tauri.echo.ios.conf.json).

import { isTauri } from '@tauri-apps/api/core';

type RedirectLoginType = 'oidc' | 'sso';

const ECHO_IDENTIFIER = 'dev.tbird.echo';
const ECHO_SCHEME_PREFIX = 'com.github.taylorbird.echo';

let iosScheme: string | null = null;

/**
 * The sign-in scheme of the echo build with this bundle ID, or null for one that isn't echo's:
 * `dev.tbird.echo` → `com.github.taylorbird.echo`, `dev.tbird.echo.dev` →
 * `com.github.taylorbird.echo.dev`. The same mapping as echoSchemeFor in echo/electron/app.ts.
 */
export function echoSchemeForIdentifier(identifier: string): string | null {
  if (!identifier.startsWith(ECHO_IDENTIFIER)) return null;
  const suffix = identifier.slice(ECHO_IDENTIFIER.length);
  if (suffix !== '' && !/^\.[a-z0-9][a-z0-9.-]*$/.test(suffix)) return null;
  return `${ECHO_SCHEME_PREFIX}${suffix}`;
}

let iosSchemeLoad: Promise<void> | null = null;

/** On an echo iPhone build, remembers its sign-in scheme; elsewhere does nothing. Started once
    from echo/init.ts; echoSignInReady waits for it. */
export function loadEchoIosScheme(): Promise<void> {
  iosSchemeLoad ??= readEchoIosScheme();
  return iosSchemeLoad;
}

/**
 * Sable's sign-in launch (src/lib/features/auth/flow/redirect-controller.svelte.ts) awaits this
 * before it builds the redirect, so a sign-in started right after launch can't fall back to
 * Sable's scheme while the bundle ID is still being read.
 */
export function echoSignInReady(): Promise<void> {
  return loadEchoIosScheme();
}

async function readEchoIosScheme(): Promise<void> {
  if (!isTauri()) return;
  try {
    const { type } = await import('@tauri-apps/plugin-os');
    if (type() !== 'ios') return;
    const { getIdentifier } = await import('@tauri-apps/api/app');
    iosScheme = echoSchemeForIdentifier(await getIdentifier());
  } catch (error: unknown) {
    console.debug('[echo auth] keeping Sable’s sign-in scheme', error);
  }
}

/** Test seam: sets the scheme loadEchoIosScheme would have found. */
export function setEchoIosSchemeForTest(scheme: string | null): void {
  iosScheme = scheme;
}

function echoRedirectScheme(): string | null {
  const bridge = (globalThis as { sableElectron?: { echoRedirectScheme?: unknown } }).sableElectron;
  const scheme = bridge?.echoRedirectScheme;
  if (typeof scheme === 'string' && scheme.length > 0) return scheme;
  return iosScheme;
}

/**
 * The redirect the core registers and signs in with, or null outside an echo app build.
 * OAuth needs a private-use URI without an authority (`…:/login`); the legacy SSO form keeps
 * Sable's `…://login`.
 */
export function echoNativeRedirectUri(loginType: RedirectLoginType): string | null {
  const scheme = echoRedirectScheme();
  if (!scheme) return null;
  return loginType === 'oidc' ? `${scheme}:/login` : `${scheme}://login`;
}
