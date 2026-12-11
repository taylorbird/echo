import { afterEach, expect, test, vi } from 'vitest';
import { echoNativeRedirectUri, echoSchemeForIdentifier, setEchoIosSchemeForTest } from './auth.js';

afterEach(() => {
  vi.unstubAllGlobals();
});

test("signs in through the echo build's own scheme", () => {
  vi.stubGlobal('sableElectron', { echoRedirectScheme: 'com.github.taylorbird.echo.dev' });
  expect(echoNativeRedirectUri('oidc')).toBe('com.github.taylorbird.echo.dev:/login');
  expect(echoNativeRedirectUri('sso')).toBe('com.github.taylorbird.echo.dev://login');
});

test("leaves Sable's schemes to Sable outside echo's Electron app", () => {
  expect(echoNativeRedirectUri('oidc')).toBeNull();
  vi.stubGlobal('sableElectron', {});
  expect(echoNativeRedirectUri('oidc')).toBeNull();
  vi.stubGlobal('sableElectron', { echoRedirectScheme: null });
  expect(echoNativeRedirectUri('sso')).toBeNull();
});

test("signs in through the echo iPhone build's own scheme", () => {
  setEchoIosSchemeForTest('com.github.taylorbird.echo');
  try {
    expect(echoNativeRedirectUri('oidc')).toBe('com.github.taylorbird.echo:/login');
    expect(echoNativeRedirectUri('sso')).toBe('com.github.taylorbird.echo://login');
  } finally {
    setEchoIosSchemeForTest(null);
  }
});

test('maps echo bundle IDs to their sign-in schemes', () => {
  expect(echoSchemeForIdentifier('dev.tbird.echo')).toBe('com.github.taylorbird.echo');
  expect(echoSchemeForIdentifier('dev.tbird.echo.dev')).toBe('com.github.taylorbird.echo.dev');
  expect(echoSchemeForIdentifier('moe.sable.app')).toBeNull();
  expect(echoSchemeForIdentifier('dev.tbird.echoes')).toBeNull();
});
