// @vitest-environment happy-dom
import { render, screen } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import type { ServerInfoView } from '#src/generated/protocol';
import type { CoreClient } from '#lib/core/client.svelte.js';
import { createCoreStub } from '#lib/core/__mocks__/context.js';
import ServerInfoHarness from './ServerInfoHarness.test.svelte';

const page: ServerInfoView = {
  server: 'example.org',
  html: '<p>Maintenance on Friday</p>',
  links: [
    {
      name: 'Your bank',
      url: 'https://evil.example/',
      destination: 'evil.example',
      icon: null,
      description: 'Sign in here',
    },
  ],
  updated_ts: null,
};

function show(serverInfo: (params: { cached: boolean }) => Promise<ServerInfoView | null>) {
  const spy = vi.fn(serverInfo);
  const core = createCoreStub({
    status: 'ready',
    rpc: { session: { serverInfo: spy } },
  }) as unknown as CoreClient;
  return { spy, ...render(ServerInfoHarness, { core }) };
}

afterEach(() => {
  vi.useRealTimers();
});

test('shows the text and where each link really leads', async () => {
  show(() => Promise.resolve(page));
  await screen.findByRole('heading', { name: 'example.org' });
  expect(screen.getByText('Maintenance on Friday')).toBeTruthy();
  const link = screen.getByRole('link', { name: /Your bank/ });
  expect(link.textContent).toContain('evil.example');
  expect(link.getAttribute('href')).toBe('https://evil.example/');
  expect(link.getAttribute('rel')).toBe('noreferrer noopener');
});

test('keeps the last copy when the server cannot be asked', async () => {
  const { spy } = show(({ cached }) =>
    cached ? Promise.resolve(page) : Promise.reject(new Error('offline'))
  );
  await screen.findByText('Maintenance on Friday');
  await vi.waitFor(() => {
    expect(spy).toHaveBeenCalledWith({ cached: false });
  });
  expect(screen.getByText('Maintenance on Friday')).toBeTruthy();
});

test('shows nothing when the server has no page', async () => {
  const { spy, container } = show(() => Promise.resolve(null));
  await vi.waitFor(() => {
    expect(spy).toHaveBeenCalledTimes(2);
  });
  expect(container.querySelector('article')).toBeNull();
});

test('asks again every hour, and stops when it is gone', async () => {
  vi.useFakeTimers();
  const { spy, unmount } = show(() => Promise.resolve(page));
  await vi.advanceTimersByTimeAsync(0);
  expect(spy).toHaveBeenCalledTimes(2);
  await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
  expect(spy).toHaveBeenCalledTimes(3);
  unmount();
  await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000);
  expect(spy).toHaveBeenCalledTimes(3);
});
