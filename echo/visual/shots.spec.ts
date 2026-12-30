import { execFileSync } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:https';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { LOGIN_PASSWORD, LOGIN_USERNAME } from '../../tests/e2e/fixtures/loginAccount';
import { COLD_BOOT_TIMEOUT } from '../../tests/e2e/pages/AppShell';
import { AuthFlow } from '../../tests/e2e/pages/AuthFlow';
import { OUT_DIR, SERVER_PAGE_PORT, SKIPPED_PATH, readState, type ShotsState } from './state';

type Scheme = 'light' | 'dark';
type View = {
  name: string;
  /** Puts the page in the view; throws when it cannot be reached. */
  open: (page: Page) => Promise<void>;
  /** Undoes `open`, so the next view starts from the room. */
  close?: (page: Page) => Promise<void>;
  /** Records measurements once the view is fully set up. */
  measure?: (page: Page) => Promise<void>;
};

const skipped: string[] = [];
let state: ShotsState;

test.beforeAll(async () => {
  const read = await readState();
  if (!read?.userId) throw new Error('the homeserver was not seeded; see global.setup.ts');
  state = read;
});

test.afterAll(async () => {
  await writeFile(SKIPPED_PATH, JSON.stringify(skipped));
});

// Opening a room would mark it read on the server, so a kept homeserver would
// lose its unread badges after one run. The app never learns the difference.
async function holdReadState(context: BrowserContext): Promise<void> {
  await context.route(/\/_matrix\/client\/[^/]+\/rooms\/[^/]+\/(receipt\/|read_markers)/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '{}' })
  );
}

// The homeserver's own page (MSC4079, echo/components/ServerInfo.svelte), which the
// throwaway homeserver doesn't publish. The app's core fetches it from a worker, out of
// reach of `context.route`, so this is a real HTTPS server: playwright.config.ts points the
// homeserver's name at it, in Chromium only.
async function serverPage(): Promise<() => void> {
  const folder = await mkdtemp(join(tmpdir(), 'echo-shots-'));
  const [key, cert] = [join(folder, 'key.pem'), join(folder, 'cert.pem')];
  execFileSync(
    'openssl',
    [
      ...['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '1'],
      ...['-subj', '/CN=test.local', '-keyout', key, '-out', cert],
    ],
    { stdio: 'ignore' }
  );
  const html =
    '<p>Welcome! The server moves to <b>new hardware on Saturday</b>, 10:00 to 11:00.</p>' +
    '<p>Bring friends: ask on <a href="https://example.org/invites">the invites page</a>.</p>';
  const body = JSON.stringify({
    'org.matrix.msc4079.server_info': {
      'm.text': [{ mimetype: 'text/html', body: html }],
      links: [
        { name: 'Status', url: 'https://status.example.org', description: 'Is it just me?' },
        { name: 'Donate', url: 'https://example.org/donate' },
        { name: 'Help room', url: 'matrix:r/help:example.org' },
        { name: 'Email the admins', url: 'mailto:admins@example.org' },
      ],
      updated_ts: Date.UTC(2026, 11, 29, 12),
    },
  });
  const server = createServer(
    { key: await readFile(key), cert: await readFile(cert) },
    (_request, response) => {
      response.writeHead(200, {
        'content-type': 'application/json',
        'access-control-allow-origin': '*',
      });
      response.end(body);
    }
  );
  await rm(folder, { recursive: true });
  await new Promise<void>((ready) => server.listen(SERVER_PAGE_PORT, '127.0.0.1', ready));
  return () => {
    server.close();
  };
}

// ECHO_SHOTS_LIVE_CSS=1 layers echo/theme.css as it is on disk over the built
// app, so CSS-only changes can be checked without the minutes-long rebuild.
// Rules deleted since the last build still apply until the next one.
async function inlineCss(path: string): Promise<string> {
  const css = await readFile(path, 'utf8');
  const parts = css.split(/@import url\('([^']+)'\);/);
  let out = '';
  for (const [index, part] of parts.entries()) {
    out += index % 2 === 0 ? part : await inlineCss(resolve(dirname(path), part));
  }
  return out;
}

async function liveCss(context: BrowserContext): Promise<void> {
  if (process.env.ECHO_SHOTS_LIVE_CSS !== '1') return;
  const css = await inlineCss(resolve(import.meta.dirname, '../theme.css'));
  await context.addInitScript((text) => {
    const add = () => {
      const style = document.createElement('style');
      style.dataset.echoLive = '';
      style.textContent = text;
      document.head.append(style);
    };
    // Init scripts can run before <head> exists.
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', add);
    else add();
  }, css);
}

async function signIn(page: Page): Promise<void> {
  const auth = new AuthFlow(page);
  await auth.open(state.baseUrl);
  await expect(auth.moreMethodsButton).toBeVisible({ timeout: 60_000 });
  await auth.revealPasswordLogin();
  await auth.signInWithPassword(LOGIN_USERNAME, LOGIN_PASSWORD);
  await finishSetup(page, auth);
}

// Sign-in lands on /rooms, which goes on to Home on desktop
// (echo/components/EmptyPane.svelte); AuthFlow's finishSetup waits for /rooms
// alone, so this is it with Home accepted too.
const SIGNED_IN = /\/(rooms|home)$/;

async function finishSetup(page: Page, auth: AuthFlow): Promise<void> {
  for (let step = 0; step < 12; step += 1) {
    await expect(page).toHaveURL(/\/(setup\/[a-z]+|rooms|home)$/, { timeout: 30_000 });
    if (SIGNED_IN.test(new URL(page.url()).pathname)) return;
    const before = page.url();
    // AuthFlow's own step picker; private to the e2e suite, reused as is.
    await expect(async () => {
      await (await auth['nextSetupAction']()).click({ timeout: 5_000 });
    }).toPass({ timeout: COLD_BOOT_TIMEOUT });
    await page.waitForURL((url) => url.href !== before, { timeout: 5_000 }).catch(() => undefined);
  }
  await expect(page).toHaveURL(SIGNED_IN);
}

async function settle(page: Page): Promise<void> {
  // Off the page, so the last click leaves no hover or tooltip behind.
  await page.mouse.move(-1, -1).catch(() => undefined);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page
    .waitForFunction(() => [...document.images].every((image) => image.complete), undefined, {
      timeout: 5_000,
    })
    .catch(() => undefined);
  // Let entrance transitions and the last sync render finish.
  await page.waitForTimeout(800);
}

async function capture(page: Page, file: string, view: View): Promise<void> {
  try {
    await view.open(page);
    await settle(page);
    await view.measure?.(page);
    await page.screenshot({ path: join(OUT_DIR, `${file}.png`) });
    // The rendered markup, to write echo's CSS against Sable's real classes.
    if (process.env.ECHO_SHOTS_DOM === '1') {
      await writeFile(join(OUT_DIR, `${file}.html`), await page.content());
    }
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    // oxlint-disable-next-line no-control-regex -- stripping terminal colours
    const reason = detail.replaceAll(/\x1b\[[0-9;]*m/g, '').split('\n')[0];
    skipped.push(`${file}: ${reason}`);
    console.warn(`[echo:shots] skipped ${file}: ${reason}`);
    // What was on screen instead, to fix the view's selectors from.
    const debug = join(OUT_DIR, '.debug', file);
    await mkdir(join(OUT_DIR, '.debug'), { recursive: true });
    await page.screenshot({ path: `${debug}.png` }).catch(() => undefined);
    // The whole error (the warning above has its first line): Playwright's call log
    // says what blocked an action, such as another element taking the click.
    // oxlint-disable-next-line no-control-regex -- stripping terminal colours
    await writeFile(`${debug}.error.txt`, detail.replaceAll(/\x1b\[[0-9;]*m/g, '')).catch(
      () => undefined
    );
    await page
      .locator('body')
      .ariaSnapshot()
      .then((snapshot) => writeFile(`${debug}.aria.yml`, snapshot))
      .catch(() => undefined);
  } finally {
    await view.close?.(page).catch(() => undefined);
  }
}

const message = (page: Page, text: string) => page.getByText(text, { exact: false }).first();

async function openGeneral(page: Page): Promise<void> {
  if (!new URL(page.url()).pathname.endsWith(encodeURIComponent(state.rooms.general))) {
    await page.goto(`/home/${encodeURIComponent(state.rooms.general)}`);
  }
  await expect(page.locator('.timeline-viewport:not(.initial)')).toBeVisible({ timeout: 45_000 });
  await expect(message(page, 'great week')).toBeVisible({ timeout: 20_000 });
}

async function closeDialogs(page: Page): Promise<void> {
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const open = page.getByRole('dialog').or(page.getByRole('menu'));
    if ((await open.count()) === 0) return;
    await page.keyboard.press('Escape');
    await page.waitForTimeout(200);
  }
}

async function roomMenu(page: Page, item: string): Promise<void> {
  await openGeneral(page);
  await page.locator('.room-header').getByRole('button', { name: 'More options' }).click();
  await page.getByRole('menuitem', { name: item, exact: true }).click();
}

const roomList: View = {
  name: 'roomlist',
  open: async (page) => {
    await page.goto('/rooms');
    await expect(page.getByRole('link', { name: /Book club/ }).first()).toBeVisible({
      timeout: 30_000,
    });
  },
};

const space: View = {
  name: 'space',
  open: async (page) => {
    await page.goto('/home');
    await page
      .getByRole('navigation', { name: 'Primary navigation' })
      .getByRole('link', { name: /Work/ })
      .first()
      .click();
    await expect(page.getByRole('link', { name: /design/ }).first()).toBeVisible({
      timeout: 15_000,
    });
  },
};

// The members side panel; the timeline shot closes it.
async function membersPanel(page: Page, open: boolean): Promise<void> {
  const toggle = page.getByRole('toolbar', { name: 'Room actions' }).getByRole('button', {
    name: 'Members',
    exact: true,
  });
  // Phones have no side panel to close.
  if (!open && !(await toggle.isVisible())) return;
  if ((await toggle.getAttribute('aria-pressed')) !== String(open)) await toggle.click();
  await expect(toggle).toHaveAttribute('aria-pressed', String(open));
}

const timeline: View = {
  name: 'timeline',
  open: async (page) => {
    await openGeneral(page);
    await membersPanel(page, false);
  },
};

const members: View = {
  name: 'members',
  open: async (page) => {
    await openGeneral(page);
    await membersPanel(page, true);
    const panel = page.getByRole('complementary', { name: 'Members' });
    await expect(panel.getByText('Priya Nair', { exact: true })).toBeVisible({ timeout: 10_000 });
  },
  close: (page) => membersPanel(page, false),
};

// echo's right panel closes with Esc, and stays closed in the next room.
const membersEscape: View = {
  name: 'members-esc',
  open: async (page) => {
    await members.open(page);
    await page.mouse.move(-1, -1);
    await page.keyboard.press('Escape');
    await expect(page.getByRole('complementary', { name: 'Members' })).toHaveCount(0);
  },
};

// #general open with its section collapsed: the open room stays, with the
// faint marker under it that says the rest are folded away.
const collapsedSection: View = {
  name: 'collapsed',
  open: async (page) => {
    await openGeneral(page);
    const heading = page.locator('.room-nav .rooms-heading[aria-expanded="true"]').last();
    await heading.click();
    await expect(page.locator('.room-nav .rooms-heading[data-state="closed"]')).toHaveCount(1);
    await page.mouse.move(-1, -1);
  },
  close: async (page) => {
    await page.locator('.room-nav .rooms-heading[data-state="closed"]').first().click();
  },
};

// The Cmd-K quick switcher over #general, drawn as echo's.
const palette: View = {
  name: 'palette',
  open: async (page) => {
    await openGeneral(page);
    await page.keyboard.press('ControlOrMeta+k');
    await expect(page.locator('.dialog-content .palette')).toBeVisible({ timeout: 5_000 });
  },
  close: async (page) => {
    await page.keyboard.press('Escape');
  },
};

const membersNextRoom: View = {
  name: 'members-next-room',
  open: async (page) => {
    await members.open(page);
    // Book club is read already, so opening it costs no other shot an unread badge.
    await page.goto(`/home/${encodeURIComponent(state.rooms['Book club'])}`);
    await expect(page.locator('.timeline-viewport:not(.initial)')).toBeVisible({ timeout: 45_000 });
    await expect(page.getByRole('complementary', { name: 'Members' })).toHaveCount(0);
  },
};

const profile: View = {
  name: 'profile',
  open: async (page) => {
    await openGeneral(page);
    await page
      .getByRole('button', { name: /^Open Alex Rivera['’]s profile$/ })
      .last()
      .click();
    // echo's modal on desktop (echo/components/ProfileModal.svelte), Sable's card on phones.
    await expect(page.locator('.profile-card, .echo-profile').first()).toBeVisible({
      timeout: 10_000,
    });
    // The folded rows fill in from the server; let them land.
    await expect(page.locator('.echo-profile .echo-card-row .skeleton')).toHaveCount(0, {
      timeout: 10_000,
    });
  },
  close: closeDialogs,
};

const settings: View = {
  name: 'settings',
  open: async (page) => {
    await openGeneral(page);
    await page.getByRole('link', { name: 'Settings', exact: true }).first().click();
    await expect(page.getByRole('navigation', { name: 'Settings sections' })).toBeVisible({
      timeout: 15_000,
    });
  },
  close: async (page) => {
    await closeDialogs(page);
    await openGeneral(page);
  },
};

const roomSettings: View = {
  name: 'modal-room-settings',
  open: async (page) => {
    await roomMenu(page, 'Settings');
    await expect(page.locator('.dialog-content-settings')).toBeVisible({ timeout: 15_000 });
  },
  close: closeDialogs,
};

// Home: every room in one list, with echo's parted rail open under its tile.
const home: View = {
  name: 'home',
  open: async (page) => {
    await page.goto('/home');
    await expect(page.locator('.echo-rail-band')).toBeVisible({ timeout: 15_000 });
    await expect(page.getByRole('link', { name: /Releases/ }).first()).toBeVisible({
      timeout: 15_000,
    });
  },
};

// Home with no room open: an empty pane, as echo-gomuks had (echo/components/EmptyPane.svelte).
// The DM tiles in the band open in Home, not under /direct (echo/places.ts).
const homeEmpty: View = {
  name: 'home-empty',
  open: async (page) => {
    await home.open(page);
    await expect(page.locator('.echo-empty-pane')).toBeVisible({ timeout: 5_000 });
    await expect(page.locator('.home-page')).toHaveCount(0);
    const dm = page.locator('.echo-rail-band a.echo-rail-dm').first();
    await expect(dm).toHaveAttribute('href', /^\/home\//, { timeout: 10_000 });
  },
};

// The same pane with the homeserver's page.
const homeServerInfo: View = {
  name: 'home-server-info',
  open: async (page) => {
    await home.open(page);
    await expect(page.locator('.echo-server-info')).toBeVisible({ timeout: 10_000 });
  },
};

// The rail's create menu, with New chat (echo/create-menu.ts).
const createMenu: View = {
  name: 'create-menu',
  open: async (page) => {
    await home.open(page);
    await page
      .getByRole('navigation', { name: 'Primary navigation' })
      .getByRole('button', { name: 'Add a room or space', exact: true })
      .click();
    await expect(page.getByRole('menuitem', { name: 'New chat' })).toBeVisible({ timeout: 5_000 });
  },
  close: closeDialogs,
};

// A DM the Work space lists only because echo added it opens in the space.
const spaceDm: View = {
  name: 'space-dm-open',
  open: async (page) => {
    await space.open(page);
    await page.locator('.echo-rail-band').getByRole('button', { name: 'Direct messages' }).click();
    await page
      .locator('.room-nav')
      .getByRole('link', { name: /Alex Rivera/ })
      .first()
      .click();
    await expect(page).toHaveURL(/\/space\/[^/]+\/[^/]+$/, { timeout: 10_000 });
    await expect(page.locator('.timeline-viewport:not(.initial)')).toBeVisible({ timeout: 45_000 });
  },
  close: async (page) => {
    await page.locator('.echo-rail-band').getByRole('button', { name: 'All chats' }).click();
  },
};

// Home narrowed to direct messages by the band's sub-filter.
const homeDirect: View = {
  name: 'home-dms',
  open: async (page) => {
    await home.open(page);
    await page.locator('.echo-rail-band').getByRole('button', { name: 'Direct messages' }).click();
    await expect(page.locator('html[data-echo-filter="dms"]')).toHaveCount(1);
  },
  close: async (page) => {
    await page.locator('.echo-rail-band').getByRole('button', { name: 'All chats' }).click();
  },
};

// The Work space with each of the band's sub-filters selected. The selected
// row's box is saved to out/.pill-<view>.json, to check the pill against it.
function spaceFilter(value: string, label: string): View {
  return {
    name: `space-${value}`,
    open: async (page) => {
      await space.open(page);
      await page.locator('.echo-rail-band').getByRole('button', { name: label }).click();
      await expect(page.locator(`html[data-echo-filter="${value}"]`)).toHaveCount(1);
    },
    measure: async (page) => {
      const row = await page
        .locator('.echo-rail-band [aria-pressed="true"]')
        .evaluate((element) => {
          const box = element.getBoundingClientRect();
          return { top: box.top, bottom: box.bottom, left: box.left, right: box.right };
        });
      await writeFile(join(OUT_DIR, `.pill-space-${value}.json`), JSON.stringify(row));
    },
  };
}

// The rail with a folder of spaces (Bridges: Signal, WhatsApp, Discord), closed
// and then open.
const folderClosed: View = {
  name: 'folder-closed',
  open: async (page) => {
    await home.open(page);
    await expect(page.locator('.rail .folder-preview')).toBeVisible({ timeout: 15_000 });
  },
};

// Clicking the closed folder opens a space in it (echo/folders.ts), and the
// folder becomes the parted band; its caret goes Home, closing it again.
const folderSpace: View = {
  name: 'folder-space',
  open: async (page) => {
    await folderClosed.open(page);
    await page.locator('.rail .folder-preview').click();
    await expect(page.locator('.rail .folder-card .echo-rail-band')).toBeVisible({
      timeout: 10_000,
    });
    await page.mouse.move(-1, -1);
  },
  close: async (page) => {
    await page.locator('.rail .folder-collapse').click();
    await expect(page.locator('.rail .folder-preview')).toBeVisible();
    await expect(page).toHaveURL(/\/home$/);
  },
};

const spaceFilters = [
  spaceFilter('all', 'All chats'),
  spaceFilter('rooms', 'Rooms'),
  spaceFilter('dms', 'Direct messages'),
  spaceFilter('recent', 'Recent'),
];

// The macOS app's chrome, which a browser never gets: echo/init.ts and Sable
// set these on <html> inside the app.
function inApp(view: View): View {
  return {
    name: view.name,
    open: async (page) => {
      await view.open(page);
      await page.evaluate(() => {
        document.documentElement.dataset.tauriOs = 'macos';
        document.documentElement.dataset.echoApp = 'macos';
        document.documentElement.dataset.clientDecorations = 'mac';
      });
    },
    close: view.close,
    measure: view.measure,
  };
}

test.describe('desktop', () => {
  test.use({ viewport: { width: 1512, height: 982 }, deviceScaleFactor: 2 });

  test('desktop', async ({ context, page }) => {
    await holdReadState(context);
    await liveCss(context);
    await signIn(page);
    // The room list first, in both themes, while every badge is still unread.
    for (const view of [
      roomList,
      home,
      homeDirect,
      space,
      timeline,
      members,
      membersEscape,
      membersNextRoom,
      profile,
      settings,
      roomSettings,
    ]) {
      for (const scheme of ['light', 'dark'] satisfies Scheme[]) {
        await page.emulateMedia({ colorScheme: scheme });
        await capture(page, `desktop-${scheme}-${view.name}`, view);
      }
    }
  });
});

test.describe('app', () => {
  test.use({ viewport: { width: 1512, height: 982 }, deviceScaleFactor: 2 });

  test('app', async ({ context, page }) => {
    await holdReadState(context);
    const closeServerPage = await serverPage();
    await liveCss(context);
    await signIn(page);
    for (const view of [home, timeline, members]) {
      for (const scheme of ['light', 'dark'] satisfies Scheme[]) {
        await page.emulateMedia({ colorScheme: scheme });
        await capture(page, `app-${scheme}-${view.name}`, inApp(view));
      }
    }
    await page.emulateMedia({ colorScheme: 'dark' });
    for (const view of spaceFilters) await capture(page, `app-dark-${view.name}`, inApp(view));
    await capture(page, 'app-dark-home-empty', inApp(homeEmpty));
    for (const scheme of ['light', 'dark'] satisfies Scheme[]) {
      await page.emulateMedia({ colorScheme: scheme });
      await capture(page, `app-${scheme}-home-server-info`, inApp(homeServerInfo));
    }
    closeServerPage();
    await capture(page, 'app-dark-create-menu', inApp(createMenu));
    await capture(page, 'app-dark-space-dm-open', inApp(spaceDm));
    await capture(page, 'app-dark-collapsed', inApp(collapsedSection));
    await capture(page, 'app-dark-palette', inApp(palette));
    await capture(page, 'app-dark-folder-closed', inApp(folderClosed));
    await capture(page, 'app-dark-folder-space', inApp(folderSpace));
    await capture(page, 'app-dark-profile', inApp(profile));
  });
});

// The phone's space drawer (echo/mobile/SpaceDrawer.svelte), the default,
// opened from the place button by the title.
async function phoneDrawer(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Spaces', exact: true }).click();
  await expect(page.getByRole('navigation', { name: 'Space drawer' })).toBeVisible();
}

const phoneDrawerOpen: View = {
  name: 'drawer',
  open: async (page) => {
    await roomList.open(page);
    await phoneDrawer(page);
  },
  close: async (page) => {
    await page.keyboard.press('Escape');
  },
};

// A long press on a room in the phone's list (echo/mobile/RoomMenu.svelte).
const phoneRoomMenu: View = {
  name: 'room-menu',
  open: async (page) => {
    await roomList.open(page);
    await page
      .locator('.echo-m-room-link')
      .first()
      .dispatchEvent('pointerdown', { pointerType: 'touch', isPrimary: true });
    await expect(page.getByRole('menuitem', { name: 'Leave room' })).toBeVisible();
  },
  close: async (page) => {
    await page.keyboard.press('Escape');
  },
};

// The phone's list in the Work space, picked in the drawer, then back Home.
const phoneSpace: View = {
  name: 'space',
  open: async (page) => {
    await roomList.open(page);
    await phoneDrawer(page);
    await page
      .getByRole('navigation', { name: 'Space drawer' })
      .getByRole('button', { name: 'Work', exact: true })
      .click();
    await expect(page.getByRole('heading', { name: 'Work', level: 1 })).toBeVisible();
  },
  close: async (page) => {
    await phoneDrawer(page);
    await page
      .getByRole('navigation', { name: 'Space drawer' })
      .getByRole('button', { name: 'Home', exact: true })
      .click();
  },
};

// Settings → echo → "Spaces along the top" (echo/mobile/layout.svelte.ts):
// the strip under the title instead of the drawer. Read once at start-up, so
// set before a reload.
const SPACES_ON_TOP = 'echo-mobile-spaces-on-top';

async function spacesOnTop(page: Page, on: boolean): Promise<void> {
  await page.evaluate(
    ([key, value]) => {
      if (value) localStorage.setItem(key, 'true');
      else localStorage.removeItem(key);
    },
    [SPACES_ON_TOP, on] as const
  );
  await page.reload();
}

function phoneStrip(page: Page) {
  return page.getByRole('navigation', { name: 'Spaces', exact: true });
}

const phoneStripList: View = {
  name: 'strip',
  open: async (page) => {
    await roomList.open(page);
    await spacesOnTop(page, true);
    await roomList.open(page);
    await expect(phoneStrip(page)).toBeVisible();
  },
};

// The Work space picked on the strip, then back Home.
const phoneStripSpace: View = {
  name: 'strip-space',
  open: async (page) => {
    await roomList.open(page);
    await phoneStrip(page).getByRole('button', { name: 'Work', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Work', level: 1 })).toBeVisible();
  },
  close: async (page) => {
    await phoneStrip(page).getByRole('button', { name: 'Home', exact: true }).click();
  },
};

// The Bridges folder opened on the strip: its caret, then its spaces in a row.
// Puts the drawer back afterwards.
const phoneStripFolder: View = {
  name: 'strip-folder',
  open: async (page) => {
    await roomList.open(page);
    await phoneStrip(page).locator('.echo-m-folder-tile').click();
    await expect(phoneStrip(page).locator('.echo-m-folder.open')).toBeVisible();
  },
  close: async (page) => {
    await phoneStrip(page).locator('.echo-m-folder-caret').click();
    await spacesOnTop(page, false);
  },
};

// A phone opens a room from its list: a room's own URL loaded from outside
// lands on the list (PhoneShell.svelte follows Sable's drawer state).
const phoneTimeline: View = {
  name: 'timeline',
  open: async (page) => {
    await roomList.open(page);
    await page
      .getByRole('list', { name: 'Rooms', exact: true })
      .getByRole('link', { name: /^general / })
      .click();
    await expect(page.locator('.timeline-viewport:not(.initial)')).toBeVisible({ timeout: 45_000 });
    await expect(message(page, 'great week')).toBeVisible({ timeout: 20_000 });
  },
};

// Settings → echo on a phone, scrolled to its "Spaces along the top" switch
// (echo/components/PhoneLayoutSettings.svelte; under Appearance until 1.7).
const phoneEchoSettings: View = {
  name: 'echo-settings',
  open: async (page) => {
    await page.goto('/settings/echo');
    const row = page.getByRole('switch', { name: 'Spaces along the top' });
    await expect(row).toBeAttached({ timeout: 15_000 });
    await row.scrollIntoViewIfNeeded();
  },
};

// The account tab's Settings, which a phone reaches through its bottom bar.
const phoneSettings: View = {
  name: 'settings',
  open: async (page) => {
    await page.goto('/settings');
    await expect(page.getByRole('navigation', { name: 'Settings sections' })).toBeVisible({
      timeout: 15_000,
    });
  },
};

for (const scheme of ['light', 'dark'] satisfies Scheme[]) {
  test.describe(`phone ${scheme}`, () => {
    test.use({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 3,
      isMobile: true,
      hasTouch: true,
      colorScheme: scheme,
    });

    test(`phone ${scheme}`, async ({ context, page }) => {
      await holdReadState(context);
      await liveCss(context);
      await signIn(page);
      for (const view of [
        roomList,
        phoneDrawerOpen,
        phoneRoomMenu,
        phoneSpace,
        phoneStripList,
        phoneStripSpace,
        phoneStripFolder,
        phoneTimeline,
        phoneSettings,
        phoneEchoSettings,
      ]) {
        await capture(page, `phone-${scheme}-${view.name}`, view);
      }
      // The same views as the iOS app draws them (echo/styles/mobile.css keys
      // its palette on data-tauri-os), set on <html> by hand as for app-mode.
      for (const view of [roomList, phoneTimeline]) {
        await capture(page, `phone-app-${scheme}-${view.name}`, {
          ...view,
          open: async (target) => {
            await view.open(target);
            await target.evaluate(() => {
              document.documentElement.dataset.tauriOs = 'ios';
              document.documentElement.dataset.echoApp = 'ios';
            });
          },
        });
      }
    });
  });
}

// The setup screens after a first sign-in, at a short desktop window: each step
// is screenshotted, and whether a wheel over it scrolls anything is recorded
// in out/.setup-scroll.json (a short window must be able to reach the
// buttons at the bottom).
test.describe('setup', () => {
  test.use({ viewport: { width: 1280, height: 440 }, deviceScaleFactor: 2 });

  test('setup', async ({ context, page }) => {
    await holdReadState(context);
    await liveCss(context);
    const auth = new AuthFlow(page);
    await auth.open(state.baseUrl);
    await expect(auth.moreMethodsButton).toBeVisible({ timeout: 60_000 });
    await auth.revealPasswordLogin();
    await auth.signInWithPassword(LOGIN_USERNAME, LOGIN_PASSWORD);
    const report: Record<string, { overflow: number; scrolled: number }> = {};
    for (let index = 0; index < 12; index += 1) {
      await expect(page).toHaveURL(/\/(setup\/[a-z]+|rooms|home)$/, { timeout: 30_000 });
      const path = new URL(page.url()).pathname;
      if (SIGNED_IN.test(path)) break;
      const step = path.split('/').pop() ?? String(index);
      await settle(page);
      await page.screenshot({ path: join(OUT_DIR, `setup-${step}.png`) });
      // How far the page overflows the window, and how far a wheel moved it.
      const overflow = await page.evaluate(() =>
        Math.max(
          ...[document.documentElement, ...document.querySelectorAll('main')].map(
            (element) => element.scrollHeight - element.clientHeight
          )
        )
      );
      await page.mouse.move(640, 300);
      await page.mouse.wheel(0, 2000);
      await page.waitForTimeout(300);
      const scrolled = await page.evaluate(() =>
        Math.max(
          window.scrollY,
          ...[...document.querySelectorAll('*')].map((element) => element.scrollTop)
        )
      );
      report[step] = { overflow, scrolled };
      await page.screenshot({ path: join(OUT_DIR, `setup-${step}-scrolled.png`) });
      const before = page.url();
      // AuthFlow's own step picker; private to the e2e suite, reused as is.
      await expect(async () => {
        await (await auth['nextSetupAction']()).click({ timeout: 5_000 });
      }).toPass({ timeout: 30_000 });
      await page
        .waitForURL((url) => url.href !== before, { timeout: 5_000 })
        .catch(() => undefined);
    }
    await writeFile(join(OUT_DIR, '.setup-scroll.json'), JSON.stringify(report, null, 2));
  });
});
