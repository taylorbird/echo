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

## replaced-badge — replaced rooms don't light the rail's tiles (2026-12-15)

- What: the Home and rooms-outside-spaces tile badges (desktop rail, phone drawer) skip replaced
  (upgraded) rooms (`echoCountedOnRail`, `echo/unread.ts`, hooked in `SidebarNav.svelte`; used
  in `echo/mobile/SpaceTiles.svelte`). "Mark as read" on those tiles skips them too.
- Why: Sable's list leaves replaced rooms out (they show under "Replaced rooms"), but its tile
  counts included them, so an old room's unread lit a tile whose list showed nothing unread.
- Drop when: Sable's tile counts skip replaced rooms.
- watch: `src/lib/features/sidebar/SidebarNav.svelte` `src/lib/features/sidebar/RoomNav.svelte`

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
