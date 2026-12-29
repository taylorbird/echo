# echo vs. Sable upstream

Where echo deliberately behaves differently from Sable, why, and when to give it up. The
hooks themselves are listed in README.md ("Hooks in Sable's files"); this file is about
behaviour. Nothing here is reported upstream: echo only reads Sable's code.

Before an upstream merge, run `echo/upstream-check.sh`. It lists the entries below whose
`watch` paths Sable has changed since echo last merged, every Sable file echo hooks into
that Sable has changed, and an SDK pin change. A flagged entry means: read Sable's
change, and if it covers the "Drop when", take Sable's version and remove echo's.

Each entry: a `##` heading, then `- watch:` with backticked paths in Sable's tree.

## receipts — main-timeline read receipts are unthreaded (2026-11-30)

- What: `MarkReadParams` sends the main timeline's read receipt unthreaded instead of
  `thread=main` (`echo/core/receipts.rs`, hooked in `api/timeline.rs`).
- Why: the SDK counts unread from a stored unthreaded receipt before a newer `thread=main`
  one (matrix-sdk `event_cache/caches/read_receipts.rs`, `stored_receipt_event_for_user`),
  so rooms read on the server and in other clients stayed unread in echo (fitness showed
  a phantom "2"). Sable-next `main` e3fc105 (2026-11-30) has the same code.
- Cost: an unthreaded receipt also clears thread replies before it on the server.
- Drop when: Sable's SDK pin picks the newer of the two receipts, or Sable stops sending
  `thread=main` from the main timeline.
- watch: `crates/sable-core/src/api/timeline.rs` `crates/sable-core/src/timelines.rs` `Cargo.toml`

## sign-in — echo builds sign in through their own scheme (2026-12-11)

- What: Electron and iPhone builds redirect OAuth/SSO to `com.github.taylorbird.echo[.suffix]`
  instead of Sable's `moe.sable.next` (`echo/auth.ts`, hooked in `redirect.ts` and
  `redirect-controller.svelte.ts`; the iPhone plist via `echo/ios/prepare.mjs`).
- Why: each echo build declares only its own scheme, so a release, a dev build and Sable
  never take each other's sign-in, and servers show echo's client, not Sable's.
- Drop when: never, while echo has its own bundle IDs. Re-check if Sable changes how the
  native redirect is chosen or the template's `CFBundleURLTypes`.
- watch: `src/lib/auth/redirect.ts` `src/lib/features/auth/flow/redirect-controller.svelte.ts` `src-tauri/ios-project.yml`

## phone-read — a room under the phone's list doesn't mark messages read (2026-12-11)

- What: on phones, going back from a room only opens the list over it, and the room stays
  mounted. echo stops its timeline from sending read receipts while the list covers it
  (`echo/mobile/covered.ts`, which reads the same drawer state `PhoneShell.svelte` shows the list from, hooked in
  `TimelineList.svelte`).
- Why: messages arriving in the room you had just left were marked read while you looked at
  the list (#23).
- Drop when: Sable unmounts the room behind its phone list, or gates reading on it.
- watch: `src/lib/features/room/room-navigation.ts` `src/lib/features/room/timeline/TimelineList.svelte` `src/lib/features/room/timeline/TimelineReadReceipt.svelte`

## replaced-badge — replaced rooms don't light the rail's tiles (2026-12-15)

- What: the Home and rooms-outside-spaces tile badges (desktop rail, phone drawer) skip replaced
  (upgraded) rooms (`echoCountedOnRail`, `echo/unread.ts`, hooked in `SidebarNav.svelte`; used
  in `echo/mobile/SpaceTiles.svelte`). "Mark as read" on those tiles skips them too.
- Why: Sable's list leaves replaced rooms out (they show under "Replaced rooms"), but its tile
  counts included them, so an old room's unread lit a tile whose list showed nothing unread.
- Drop when: Sable's tile counts skip replaced rooms.
- watch: `src/lib/features/sidebar/SidebarNav.svelte` `src/lib/features/sidebar/RoomNav.svelte`

## hidden-notifications — every counted notification can be found and cleared (2026-12-29)

- What: the Inbox lists, and "mark as read" clears, rooms with a notification but no unread
  message (`inbox.ts`, `nav-rooms.ts`; Sable's af498cf8e taken early). Reading the last shown
  message also covers hidden events after it (`past_hidden_events` in `echo/core/receipts.rs`,
  after Sable's 312461859). echo's receipt is unthreaded, so it stops before a thread reply,
  which it would otherwise mark read.
- Why: the Dock and the bell counted notifications that no room or Inbox row showed (#26).
- Drop when: Sable is merged past both commits. Take its `inbox.ts` and `nav-rooms.ts`; drop
  `past_hidden_events` only together with the receipts entry above.
- watch: `src/lib/features/inbox/inbox.ts` `src/lib/features/sidebar/nav-rooms.ts` `crates/sable-core/src/api/timeline.rs`

## iphone-notifications — Sable's push fixes taken early, and retried loads (2026-12-29)

- What, from Sable: a room keeps its live messages when a notified one can't be loaded
  (38f952300, whole); a notification client keeps its caches in memory (2596b6af1, adapted)
  and fetches missing keys from the backup (0172ac633, adapted); the app sets the iOS icon
  badge (from 8c27b94a9) and again when it comes back (cc063ca39).
- What, echo's own: a failed room open or page load is logged and retried (`echo/retry.ts`).
- Why: #1, #2 and #3. The extension shared the app's event cache and its lock; when the app
  can't take that lock in about a second the SDK fails the room open.
- Drop when: Sable is merged past those commits: take its version of each file. Keep
  `echoRetry` only if Sable still shows the error at the first failure.
- watch: `crates/sable-core/src/session.rs` `src/lib/platform/badge.ts` `src/lib/rooms/timeline.svelte.ts` `src-tauri/src/ios.rs`

## push — iOS push goes through echo's Sygnal (2026-11-20)

- What: an echo iOS build rewrites `pushNotificationDetails` to echopg.tbird.dev and its
  own bundle ID (`echo/push.ts`, hooked in `runtime-config.ts`).
- Why: APNs only accepts pushes for the app's own bundle ID; Sable's gateway has no key
  for echo's.
- Drop when: never, while echo has its own bundle IDs. Re-check if Sable changes how
  push config is read.
- watch: `src/lib/config/runtime-config.ts` `static/config.json` `src/lib/features/notifications/native-push.ts`

## nickname — clicking a sender mentions their room name (2026-10-30)

- What: a fix in Sable's `TimelineItem.svelte`: the mention uses `roomIdentity.name`, not
  your private nickname for them.
- Why: the nickname leaked into the message text.
- Drop when: Sable's `message-sender.svelte.ts` (`mention`) stops using the nickname.
  Until then, carry the fix there on merge.
- watch: `src/lib/features/room/timeline/TimelineItem.svelte` `src/lib/features/room/timeline/message-sender.svelte.ts`

## widget-fix — Sable's widget fix cherry-picked early (2026-11-18)

- What: upstream 200c08d89 cherry-picked as 67f129329 ahead of a full merge.
- Drop when: the next upstream merge, which should show it as already applied.
- watch: `src/lib/features/widgets`
