# echo

echo is a fork of [Sable](https://git.sable.moe/SableClient/Sable-next). Everything that makes
it echo lives in this folder, so that merging Sable's upstream stays cheap: echo changes Sable's
own files only with one-line hooks, listed below. Before adding another hook, see if the change
can live here instead.

## What's here

- `theme.css` — echo's look (palette, Inter / Fira Code) over Sable's design tokens, loaded
  right after `src/styles.css`. Outside `src/` because Sable's theme check allows literal
  colours only in `src/styles.css`. It imports one file per UI area from `styles/`
  (frame, rail, roomlist, timeline, panels, popups, profile, loading), each targeting Sable's own
  markup and written against `design/SPEC.md`. Those layout rules are desktop only
  (`width >= 48rem`); `mobile.css` and `mobile-timeline.css` are the phone's (`width < 48rem`).
- `mobile/` — echo's own phone UI, separate from the desktop's (decided 2026-10-20: phones get
  their own screens, sharing Sable's core and stores). `Shell.svelte` is where Sable mounts its
  phone drawer: on a phone with echo on it mounts `PhoneShell.svelte` instead — the room list
  screen (`RoomListScreen.svelte`) with the open page pushed over it, swiped back from the left
  edge — and anywhere else Sable's drawer as before. A place (Home or a space) is picked from
  `SpaceTiles.svelte`, the desktop rail's places. By default they are a column in
  `SpaceDrawer.svelte`, which slides over the list from the place button by the title or a
  swipe from the left edge. With Settings → Appearance → "Spaces along the top"
  (`layout.svelte.ts`, `components/PhoneLayoutSettings.svelte`) they are a row under the
  title instead, on a dark header cut off from the list by a hard rule, with the glow pill
  floating under the open place; the swipe still opens the drawer. A long press on a room opens
  `RoomMenu.svelte`, a shorter version of Sable's room menu (read state, notifications,
  settings, leave). The list is direct messages over rooms; the rail's sub-filters have
  no place on the phone for now (the chips were dropped 2026-11-04). Sable's bottom bar
  stays for search, inbox and account.
- `ios/` — the iOS app: `prepare.mjs` writes echo's copy of Sable's Xcode template and icon
  catalog before `tauri ios init` (iPhones portrait only); `sim.sh` runs the dev build, or with
  `--bundled` the self-contained one, in a named simulator; `device.sh` signs and installs the
  self-contained one on a connected iPhone.
- `tauri.echo.ios.conf.json` — merged after `tauri.echo.conf.json` for iOS: the dev bundle ID,
  echo's Xcode template, no development team, Vite on port 3027.
- `components/` — the few pieces of echo's UI that CSS can't draw, each mounted from Sable's
  markup by a one-line hook (below).
- `layout.ts` — echo's desktop geometry that lives in Sable's script (the room list's width, and
  the 14px root the timeline sizes inline media from).
- `active.ts` — whether echo's layer is running (`init.ts` switches it on). Where echo changes
  what Sable shows rather than how it looks (extra DMs in a list, panels starting closed,
  muted-room dots, the rail band) it checks this, so Sable's component tests, which render
  without the app's layout, keep testing Sable.
- `init.ts` — start-up: echo's defaults where they differ from Sable's (Home on in the rail and
  the composer's formatting toolbar open, on desktop; on macOS Sable's own title bar, which puts the window in overlay style so the panes can run to
  the top edge), and in the macOS app (Tauri or Electron) the headers as window drag regions, and `data-echo-app` on
  `<html>`, which the app look in `styles/` keys on.
- `panels.ts` — echo's right panel: each room opens with it closed (Sable reopened a
  remembered members panel in every room), and Esc closes it. Desktop only.
- `space-dms.ts` — which DMs a place lists, as echo decided: a space lists DMs with members of
  it or a space below it, the rooms outside spaces list every DM. Desktop only.
- `places.ts` — where a room opens, as echo-gomuks did it: Home is one more place in the rail,
  so a room opens in the place that's open when it lists the room (Home lists every chat, a
  space its rooms and the DMs `space-dms.ts` adds, the rooms outside spaces — the globe tile —
  those rooms and every DM), otherwise in its space or Home, never in direct messages, whose
  rail tile echo hides (`styles/rail.css`). Sable's flows that land on `/rooms` by `goto`
  (sign-in, account switching) go on to Home (`components/EmptyPane.svelte`); the tile stays.
- `outside-spaces.ts` — the rooms outside spaces' globe on their rail tile.
  Start-up with no room to restore lands in Home, and Sable's flows that open a DM at
  `/direct/<id>` (New chat, a DM invite) go on to it in Home (`components/DirectRoom.svelte`).
  Desktop only.
- `create-menu.ts` — "New chat" in the rail's create (+) menu, since the direct messages section
  that offered it has no tile. Desktop only.
- `folders.ts` — a space folder in the rail is open exactly while one of its spaces is: clicking
  a closed folder opens its last space (or its first), and its caret goes Home. Sable's
  expanded-with-nothing-open step is gone. Desktop only.
- `unread.ts` — echo's unread indicators: a muted room with unread messages still gets its badge
  in the room list and rail (Sable's core clears a muted room's counts), on the desktop and the
  phone.
- `ring.ts` — what a room's badge ring shows (colour and content: count, "@", dot or emoji),
  drawn by `components/RoomRing.svelte` in the room list's badge lane, on the desktop and in the
  phone's list (`mobile/RoomListScreen.svelte`).
- `reactions.svelte.ts` — reactions to your messages in the room list: a 5-second pop of the
  emoji and a "reacted to" preview, and with "show reactions as notifications" on a marker
  until you open the room (kept per account on this device). Fed by `core/reactions.rs`.
- `core/` — echo's Rust in Sable's core, compiled into `crates/sable-core` with `#[path]`
  modules: `reactions.rs` reports reactions to your messages from sync, and those the event
  cache decrypts later when their keys come, as `echo` core events, each with its age on the
  server's clock; `brand.rs` is the name servers see (sign-in, new devices, pushers): "echo",
  in every build, and the OAuth `client_uri` for echo's sign-in schemes (see Identity and updates);
  `server_info.rs` fetches and cleans your homeserver's own page (MSC4079), which
  `components/ServerInfo.svelte` shows in the desktop's empty pane, unless Settings → echo →
  "Show your server's page" is off (`server-info.svelte.ts`);
  `receipts.rs` sends the main timeline's read receipts unthreaded, so a room you've read is
  read in echo too, as it is on the server and in other clients, and only when they move your
  receipt forward, as the SDK's timeline checks for its own.
- `auth.ts` — the OAuth/SSO redirect in echo's apps: the build's own scheme, which the
  Electron preload passes in (`echoRedirectScheme`) and the iPhone app works out from its bundle
  ID at startup (`loadEchoIosScheme`, from `init.ts`).
- `settings.ts` — echo's own settings as panels in Sable's settings pages (the reaction
  settings, under Notifications). Kept on this device.
- `settings-category.ts` — echo's own category in the settings list, "echo" (`/settings/echo`),
  for settings that belong to no Sable page. Its "Room list" panel is
  `components/EchoSettings.svelte` (desktop only); its "Feedback" panel,
  `components/FeedbackSettings.svelte`, holds echo's feedback form
  (`components/FeedbackForm.svelte`). It posts to echo's feedback service
  (`https://feedback.tbird.dev/v1/echo`, `feedback.ts`; a separate project), which files a
  public GitHub issue and answers with its link; the form says so before anyone sends. Email
  and a hand-written GitHub issue stay as fallbacks. The profile page has the same form in a
  "Send feedback" sheet (`components/ProfileFeedback.svelte`).
- `row-spaces.ts`, `space-icons.svelte.ts`, `components/RoomSpaces.svelte` — in All chats, the
  avatar of each rail space a room or DM is in, as small circles on the edge of the row's avatar (a DM
  counts as in a space by `space-dms.ts`'s rule). On by default; Settings → echo → Room list turns it off.
- `branding.ts` — swaps "Sable" for "echo" in every locale bundle as it loads. Strings about
  the Sable project itself keep its name. In tests it follows `active.ts`, so Sable's own
  component tests see Sable's text. `echoAppName` is the name where Sable writes it in markup.
- `brand/logo.svg` — the in-app logo. `icons/` — native app icons, generated with
  `pnpm tauri icon /path/to/echo-icon-facet-split-squircle.png --output echo/icons`.
- `tauri.echo.conf.json` — merged over `src-tauri/tauri.conf.json` by the echo tasks: name,
  bundle ID, window, icons, update feed.
- `tauri.echo.release.conf.json` — merged on top for releases: bundle ID `dev.tbird.echo`, echo's
  version, Developer ID signing and updater artifacts. `release.sh` builds with it.
- `electron/` — the desktop app on Electron (Sable's desktop shell since 2026-10-21; Tauri stays
  for mobile). `build.sh` packages it with Sable's `electron/package.mjs`, passing echo's
  identifier, name, icon (`icons/echo.icon`), permission prompts and update feed as
  electron-builder overrides; `dev.sh` runs it against the Vite dev server. `app.ts` tells the
  main process it is echo (from the identifier it was built with) and which sign-in scheme the
  build has, `updater.ts` points electron-updater at `taylorbird/echo`. None of them import
  Electron: Sable's main process passes in what they need. `electron-builder.echo.ts` is the
  config `build.sh` packages with (Sable's base config and the build's own scheme), and
  `check-url-schemes.sh` fails the build unless the app's Info.plist declares that scheme only.
- `release-electron.sh` — a signed, notarized Electron release with its update feed
  (`latest-mac.yml`). Releases up to 1.3.0 also carried a Tauri updater feed (`latest.json`) for
  Tauri echo 1.0 and echo-gomuks 0.7 installs; 1.4 dropped it.
- `UPSTREAM.md` — where echo deliberately behaves differently from Sable, why, and when to drop
  it. `upstream-check.sh` (read-only) lists what Sable changed since echo's last merge in those
  places, in the Sable files echo hooks, and in the matrix-sdk pin. Run it before an upstream merge.
- `visual/` — `mise run echo:shots`: screenshots of the signed-in web app against a throwaway
  homeserver with fake data. See `visual/README.md`.

Fonts are in `static/fonts/echo/`, since that's where Vite serves static files from.

## Themes

echo's own look is the default theme: with no theme loaded, echo draws the colours in
`styles/frame.css` and the other `styles/` files. Sable themes (`.sable.css` files, Settings →
Appearance, from Sable's catalog or a file) work as they do in Sable. A theme sets Sable's
tokens (`--bg-container`, `--primary-main` and so on) on `body.remote-theme`, and
`styles/themes.css` fills every echo colour from them: the rail, room list, chat pane, badge
rings, sender names, glows, shadows and dialog dims. `themes.test.ts` fails when an echo
colour token has no line there.

**echo extensions.** A theme can also set echo's own tokens, in the same block as its Sable
tokens. Sable ignores names it doesn't know, so one file works in both apps. Write them as
`--echo-*` (or `--sable-echo-*`; Sable renames `--sable-` names on load). The ones a theme is
most likely to want:

| Token | What it colours | Filled from, when the theme doesn't set it |
| --- | --- | --- |
| `--echo-rail` | Space rail | `--surface-var-container` |
| `--echo-roomlist` | Room list and room header | `--bg-container` |
| `--echo-chat` | Chat pane | `--surface-container` |
| `--echo-composer` | Message box | `--surface-container-hover` |
| `--echo-band` | Rail sub-filter band | `--sec-container` |
| `--echo-room-name`, `--echo-preview` | Room list text | `--bg-on-container` |
| `--echo-section-ink`, `--echo-kind-glyph` | Section titles, room glyphs | `--primary-main` |
| `--echo-accent-glow`, `--echo-room-glow` | Rail pill, open room's bar | `--primary-main` |
| `--echo-ring-unread`, `-mention`, `-reaction`, `-muted` | Badge rings (any colour) | primary, crit, success, sec |
| `--echo-ring-*-ink` | Text inside each ring | the ring colour mixed with the text colour |
| `--echo-ring-glow`, `--echo-ring-wash` | Ring glow and row tint strength (`0%` turns off) | `35%`, `6%` |
| `--echo-sender-0` … `-9` | Sender names (echo hashes over ten) | the theme's `--mx-uc-1…8`, else Sable's own colours |
| `--echo-timeline-highlight` | Messages that mention you | `--warn-main` at 16% |
| `--echo-pane-shadow`, `--echo-pane-edge` | The panes' raised shadow and light edge | `--shadow-color`, the text colour at 7% |
| `--echo-m-top`, `--echo-m-top-rule` | Phone: the room list's header band and its rule | `--surface-var-container`, `--bg-container-line` |
| `--echo-m-shadow`, `--echo-m-scrim` | Phone: the sliding screens' and drawer's shadow, the dim behind the drawer | `--shadow-color` at 60%, `--overlay` |

The full list is `styles/themes.css`. An example:

```css
/*
@sable-theme
name: Catppuccin Mocha for echo
kind: dark
*/
body.sable-remote-theme {
  --sable-bg-container: #181825;
  /* … the rest of the Sable tokens … */

  --echo-rail: #11111b;
  --echo-ring-mention: #f38ba8;
  --echo-ring-glow: 0%;
}
```

## Hooks into Sable's files

| File | Hook |
| --- | --- |
| `src/routes/+layout.svelte` | `import '../../echo/theme.css'` after `styles.css` |
| `src/routes/+layout.svelte` | `import '../../echo/init.js'` after the theme |
| `src/lib/locales.ts` | `brandLocale(...)` around the loaded bundle |
| `src/lib/i18n.ts` | `brandLocale(en)` for the built-in English fallback |
| `src/lib/ui/SableBrandMark.svelte` | logo import points at `echo/brand/logo.svg` |
| `src/lib/features/sidebar/AppShell.svelte` | room list starts at `ECHO_ROOM_NAV_WIDTH` (`echo/layout.ts`) instead of 288 |
| `src/lib/features/sidebar/AppShell.svelte` | `MobileNavDrawer` imported from `echo/mobile/Shell.svelte`: echo's phone shell on a phone, Sable's drawer otherwise |
| `src/lib/features/sidebar/RoomNav.svelte` | `<EchoRoomPreview>` (`echo/components/RoomPreview.svelte`) after each room's name |
| `src/lib/features/sidebar/RoomNav.svelte` | `rooms` wrapped in `echoSectionRooms(…)` (`echo/space-dms.ts`): a space's and the unspaced list's DMs |
| `src/lib/features/sidebar/NavigationRail.svelte` | `<EchoRailBand>` (`echo/components/RailBand.svelte`) after each rail tile: the parted band under the open one |
| `src/lib/features/room/RoomView.svelte` | `const panels = echoRoomPanels(new RoomPanels())` (`echo/panels.ts`) |
| `src/lib/features/room/RoomView.svelte` | `MentionProfile` imported from `echo/components/ProfileModal.svelte`: echo's centred profile modal on desktop, Sable's popover otherwise |
| `src/lib/features/sidebar/RoomNav.svelte` | `MentionProfile` imported from `echo/components/ProfileModal.svelte`, as in `RoomView.svelte` (call participants) |
| `src/lib/ui/primitives/identity-color.ts` | `senderColor` returns through `echoSenderColor(…)` (`echo/sender-color.ts`): echo-gomuks's ten colours and formula |
| `src/lib/features/room/members/members.ts` | your own name takes `echoSenderColor(…)` instead of the plain text colour (two call sites) |
| `src-tauri/src/lib.rs`, `tray.rs`, `webkit.rs`, `Info.plist` | "Sable" → "echo" in the macOS permission prompts, the tray tooltip and the proxy error dialog |
| `src/lib/ui/motion.ts` | `shouldReduceMotion` passes the system query through `echoSystemReducedMotion(…)` (`echo/motion.ts`): Sable's own setting decides |
| `src/lib/rooms/permalink.ts` | `sectionPath` returns `echoRoomPath(…)` (`echo/places.ts`) when echo picks the place (two lines) |
| `src/routes/(app)/+page.svelte` | start-up fallback is `echoStartPath() ?? resolve('/(app)/rooms')` (`echo/places.ts`): Home |
| `src/lib/features/sidebar/RoomNav.svelte` | `roomHref`'s last fallback is `echoRoomPath(…) ?? …/home/…` (`echo/places.ts`): a space's DMs open in the space |
| `src/routes/(app)/home/+page.svelte` | `HomeLanding` imported from `echo/components/EmptyPane.svelte`: an empty pane on desktop |
| `src/routes/(app)/rooms/+page.svelte` | `HomeLanding` imported from `echo/components/EmptyPane.svelte`, as for Home |
| `src/lib/features/room/timeline/timeline-layout.ts` | `ROOT_FONT_PX = echoRootFontPx(16)` (`echo/layout.ts`): 14 on echo's desktop |
| `src/routes/(app)/direct/[roomId]/+page.svelte` | `RoomOrForumPage` imported from `echo/components/DirectRoom.svelte`: on to the room in Home |
| `src/lib/features/sidebar/NavigationRail.svelte` | `folderOpen` returns `echoFolderOpen(…) ?? …`, and the folder's tile and caret try `echoEnterFolder(…)` / `echoLeaveFolder(…)` before Sable's toggle (`echo/folders.ts`) |
| `src/lib/features/sidebar/NavigationRail.svelte` | `...echoCreateEntries()` (`echo/create-menu.ts`) first in the create menu: New chat |
| `src/lib/features/sidebar/NavigationRail.svelte` | the rooms outside spaces' tile icon is `echoUnspacedIcon(…)` (`echo/outside-spaces.ts`): the globe; and its import |
| `src/lib/rooms/room-list.svelte.ts` | `badgeUnreadFor` starts from `echoBadgeCounts(room)` (`echo/unread.ts`) instead of `roomUnread(room)` |
| `electron/src/updater.ts` | `echoUseUpdateFeed(autoUpdater)` after Sable's `setFeedURL` (`echo/electron/updater.ts`): echo's feed in echo builds, background download and install on quit, and a log at `~/Library/Logs/echo/<identifier>-updater.log` |
| `electron/src/main.ts` | `echoBranded(…)` around the core's `serviceName` and the screen-recording dialog's text (`echo/electron/app.ts`) |
| `electron/src/main.ts` | `DEEP_LINK_SCHEMES` is `echoDeepLinkSchemes() ?? (…)` (`echo/electron/app.ts`): only the build's own scheme |
| `electron/src/main.ts` | `registerDeepLinks` skips `setAsDefaultProtocolClient` when `ECHO_BUILD`: the Info.plist declaration routes echo's schemes |
| `electron/src/preload.ts` | `echoRedirectScheme: ECHO_SCHEME` (`echo/electron/app.ts`) in the `sableElectron` bridge, and its import (two lines) |
| `electron/package.mjs` | the builder config is `process.env.SABLE_BUILDER_CONFIG ?? …`: `build.sh` passes `echo/electron/electron-builder.echo.ts` |
| `src/lib/auth/redirect.ts` | `nativeRedirectUri` returns `echoNativeRedirectUri(…)` (`echo/auth.ts`) first when there is one, and its import (three lines) |
| `src/lib/features/auth/flow/redirect-controller.svelte.ts` | `await echoSignInReady()` (`echo/auth.ts`) before the redirect is built, so the iPhone app's scheme is known, and its import (two lines) |
| `src/lib/features/room/timeline/TimelineList.svelte` | `reading` also needs `!echoRoomCovered(page.state.mobileDrawer)` (`echo/mobile/covered.ts`): a room under the phone's list doesn't mark messages read; one statement, plus its import |
| `src/lib/features/sidebar/AccountManager.svelte` | `<EchoProfileFeedback />` (`echo/components/ProfileFeedback.svelte`) under the Settings button: "Send feedback" on the profile page, and its import (two lines) |
| `src/lib/features/sidebar/SidebarNav.svelte` | `homeRooms` also needs `echoCountedOnRail(room)` (`echo/unread.ts`): replaced rooms add nothing to the Home and rooms-outside-spaces tile badges, as the list leaves them out; and its import (two lines) |
| `src/lib/features/inbox/inbox.ts`, `src/lib/features/sidebar/nav-rooms.ts` | not hooks but Sable's own fix (af498cf8e) taken early: the Inbox lists, and "mark as read" clears, rooms with a notification but no unread message (five lines, and their tests). Take Sable's version on the next merge |
| `src/lib/rooms/timeline.svelte.ts` | opening a room and loading older or newer messages go through `echoRetry` (`echo/retry.ts`): a failure is logged and tried again twice before "Unable to load messages" (three calls, and its import) |
| `crates/sable-core/src/session.rs`, `src/lib/platform/badge.ts`, `src-tauri/src/ios.rs`, `src/routes/(app)/+layout.svelte` | not hooks but Sable's own iPhone fixes taken early (see UPSTREAM.md, "iphone-notifications"). Take Sable's version on the next merge |
| `src/lib/features/sidebar/RoomNav.svelte` | `<EchoRoomSpaces {room} />` (`echo/components/RoomSpaces.svelte`) after each row's avatar, in the expanded list only: its spaces on the avatar's edge |
| `src/lib/features/sidebar/RoomNav.svelte` | `<EchoRoomRing {room} />` (`echo/components/RoomRing.svelte`) first in each row's badge lane (`.room-status`) |
| `src/lib/config/runtime-config.ts` | `runtimeConfig` passes `config.json` through `echoRuntimeConfig` (`echo/push.ts`) before parsing, and its import (two lines): an echo iOS build pushes through echo's Sygnal under its own bundle ID |
| `src/lib/features/settings/category-panels.ts` | `echoReactionSettings` (`echo/settings.ts`) in the Notifications panels; `echo: echoCategoryPanels`, the panels of echo's own category (room list, the phone's "Spaces along the top", and Updates) |
| `src/lib/features/settings/sections.ts` | `...echoSettingsNavGroups` between the Behavior and About groups of `settingsNavGroups` (`echo/settings-category.ts`): echo's own group in the settings sidebar |
| `src/lib/settings/registry.ts` | `...echoSettingsCategories` (`echo/settings-category.ts`) before the developer category: echo's own "echo" category; and its import |
| `src/lib/features/settings/CustomThemes.svelte` | `toasts` imported as `echoThemeToasts` (`echo/theme-notice.svelte.ts`): theme changes confirm inline in echo, by Sable's toast otherwise; `<EchoThemeNotice hidden={catalogOpen} />` (`echo/components/ThemeNotice.svelte`) under the buttons |
| `src/lib/features/settings/ThemeCatalog.svelte` | `<EchoThemeNotice bar />` as the catalog's last child: the confirmation in its bottom bar |
| `crates/sable-core/src/lib.rs` | `#[path = "../../../echo/core/reactions.rs"] mod echo_reactions;` (two lines) |
| `crates/sable-core/src/accounts.rs` | `self.echo_watch_reactions(&client, generation);` with Sable's other watchers |
| `crates/sable-core/src/lib.rs` | `#[path = "../../../echo/core/receipts.rs"] mod echo_receipts;` (two lines) |
| `crates/sable-core/src/lib.rs`, `crates/sable-core/src/api/session.rs` | `#[path = "../../../echo/core/server_info.rs"] mod echo_server_info;` (two lines), and `server_info` with its `ServerInfoParams` import in the `session` calls (two lines): `core.rpc.session.serverInfo` |
| `crates/sable-core/src/api/timeline.rs` | `MarkReadParams` sends its receipt through `echo_receipts::mark_read` (`echo/core/receipts.rs`), one line in place of five: the main timeline's read receipt is unthreaded, not `thread=main`, so echo's unread counts agree with the server and other clients. Its tests (`messages.rs`, `sdk_timeline_tests.rs`) expect an unthreaded receipt for main-timeline reads (four lines) |
| `crates/sable-core/src/protocol.rs` | a `CoreEvent::Echo { event }` variant carrying echo's own JSON events (five lines; `src/generated/protocol.ts` regenerated with `mise run generate:types`) |
| `vitest.config.ts` | `'echo/**/*.test.ts'` in the node project's `include`, so echo's unit tests run |
| `crates/sable-core/src/lib.rs` | `#[path = "../../../echo/core/brand.rs"] mod echo_brand;` (two lines) |
| `crates/sable-core/src/session.rs` | OAuth `client_name` is `echo_brand::APP_NAME` (`echo/core/brand.rs`) instead of "Sable" |
| `crates/sable-core/src/session.rs` | a native client's `client_uri` is `echo_brand::native_client_uri(scheme)`, falling back to Sable's `reverse_dns_url(scheme)` (one expression, wrapped by rustfmt) |
| `crates/sable-core/src/auth.rs` | `initial_device_display_name(echo_brand::APP_NAME)` for password and SSO sign-in (two lines) |
| `crates/sable-core/src/registration.rs` | the new account's `initial_device_display_name` is `echo_brand::APP_NAME`, and its test expects it |
| `crates/sable-core/src/notifications.rs` | a pusher's fallback name is `echo_brand::APP_NAME`, and its test expects it (three lines) |
| `crates/sable-core/src/media.rs` | the avatar fetcher's `user_agent(echo_brand::APP_NAME)` |
| `src/lib/features/settings/AboutSettings.svelte` | the heading is `echoAppName('Sable')` (`echo/branding.ts`): "echo" |
| `src/lib/ui/TitleBar.svelte` | the title is `echoAppName('Sable')` (`echo/branding.ts`), as on the About page |
| `src/lib/features/notifications/notifications.svelte.ts` | a notification's body is `echoNotificationBody(lines, summarise)` (`echo/notification-body.ts`): the latest message and "(+N more)" on one line, where Sable stacks up to five lines that macOS draws outside the banner; and its import |
| `src/lib/features/room/timeline/TimelineItem.svelte` | not a hook but a fix to Sable: clicking a sender's name mentions them by their room name (`roomIdentity.name`), not your private MSC4529 nickname for them, which went out in the message's text. Upstream has moved this to `message-sender.svelte.ts` (`mention`) with the same bug: carry it there on the next merge |

## Running

- `mise run echo:electron:build` — the branded Electron app (`dev.tbird.echo.dev`, ad-hoc signed)
  in `electron/release/mac-arm64/echo.app`; `-- --identifier dev.tbird.echo.test --version X.Y.Z`
  for other identities.
- `mise run echo:electron:dev` — the Electron app against the Vite dev server.
- `echo/release-electron.sh <version|patch|minor>` — the Electron release (see above).
- `mise run echo:dev` — the branded app for this desktop, with live reload.
- `mise run echo:build` — a branded, unsigned build.
- `mise run echo:ios:init` — generate the iOS Xcode project (`src-tauri/gen/apple`, gitignored)
  with echo's name, icon and dev bundle ID. Again after Sable's `src-tauri/ios-project.yml`
  changes.
- `mise run echo:ios "iPhone 16 Pro"` — the iOS app in the Simulator with live reload
  (`tauri ios dev`). Tauri only runs it on a simulator with Xcode's own iOS version; with an
  older runtime it opens Xcode instead. Then use `mise run echo:ios:sim "iPhone 16 Pro"`, which
  builds with xcodebuild and launches it there itself (`ios/sim.sh`).
- `mise run echo:ios:sim --bundled "iPhone 16 Pro"` — the same, with the web app built into the
  app as a release carries it: it runs with no dev server, and the script exits once it's up.
  Without Simulator.app the app runs headless; `xcrun simctl io booted screenshot` sees it.
- `mise run echo:ios:build` — an unsigned debug build for the simulator (same runtime caveat;
  `echo:ios:sim --bundled` works around it).
- `ECHO_IOS_TEAM=<team id> mise run echo:ios:device [name]` — the self-contained app on a
  connected iPhone (the first paired one without a name) or a named iPad, over USB or the local
  network, signed with your Apple Development identity, installed and launched
  (`ios/device.sh`). The device needs Developer Mode on and must stay unlocked. Xcode
  registers the app IDs and the device, but their capabilities must be turned on in the
  developer portal once: App Groups (`group.<bundle id>`), Data Protection (Complete Until First
  User Authentication), Communication Notifications and Push Notifications, on the app's ID and
  on its `.notifications` extension's.
- `echo/release.sh <version|patch|minor>` — a signed, notarized release published to
  `taylorbird/echo` with its updater feed (`latest.json`). Write `echo/RELEASE_NOTES.md` first.

Plain `mise run tauri dev` still runs unbranded Sable.

## Identity and updates

Dev and test builds use the bundle ID `dev.tbird.echo.dev`, so they don't collide with an
installed echo. (Not `dev.tbird.echo-dev`: that was echo-gomuks's dev data folder.) Releases use
`dev.tbird.echo`, which the gomuks-based echo (now
[echo-gomuks](https://github.com/taylorbird/echo-gomuks)) used. Its installed copies, and
Tauri echo 1.0's, check `taylorbird/echo`'s latest release for a `latest.json`, which Electron
releases stopped publishing in 1.4. Installs that took a release carrying it (up to 1.3.0) are
Electron echo now and update through `latest-mac.yml`; any still on Tauri stop finding updates
once 1.4 is the latest release. echo no longer removes the old app's leftover files (dropped
2026-10-30: no compatibility with echo-gomuks is kept).

Sign-in comes back to the app through a URL scheme of its own, mapped from the identifier
(`echo/electron/app.ts`): `dev.tbird.echo` uses `com.github.taylorbird.echo`, and a dev or test
build `com.github.taylorbird.echo<suffix>` (`dev.tbird.echo.dev` →
`com.github.taylorbird.echo.dev`), so an installed release and a dev build never take each
other's sign-in. The OAuth redirect is `<scheme>:/login`, the legacy SSO one `<scheme>://login`.
Each build declares only its own scheme in its Info.plist and doesn't take it over at run time
(no `setAsDefaultProtocolClient`). The core registers these with `client_uri`
`https://github.com/taylorbird/echo` (`echo/core/brand.rs`): MAS requires the scheme to start
with the reversed host (`com.github`) and never fetches the page, so echo needs no website.
Signed-in accounts don't need the old `moe.sable.next` scheme: a re-authentication whose
redirect differs from the stored client's registers a new client for the same device. Echo
builds dropped `moe.sable.next` outright, the iPhone app too: `echo/ios/prepare.mjs` swaps it out
of the Info.plist template for the build's own scheme, `plugins.deep-link` in
`tauri.echo.ios.conf.json` (and `testflight.sh` for the release) names the same one, and
`testflight.sh` refuses an archive that declares any other. An
unpackaged `dev.sh` copy declares nothing, so its sign-in ends in the browser at a
`com.github.taylorbird.echo.dev:/login?…` URL to hand to the running copy by hand.

## Upstream

Remotes: `upstream` (Sable's GitHub mirror) and `sable-forgejo`. Merge upstream weekly: in a
replay of Sable's history, echo's layer merged cleanly across 1 to 8 weeks of upstream changes,
but files like `RoomView.svelte` and `TimelineItem.svelte` change ~100 times a month, so keep
hooks in them small and merge often. Sable doesn't accept AI-assisted contributions, so nothing
here goes upstream.

The root `README.md` is echo's, for people installing the app; Sable's lives at
`SABLE_README.md`. When a merge conflicts on `README.md`, keep echo's and carry Sable's changes
into `SABLE_README.md` (its relative links point one folder up, `../`).
