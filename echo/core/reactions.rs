// echo: tells the room list when someone reacts to one of your messages
// (echo/reactions.svelte.ts draws it, echo/design/SPEC.md §4.6). Included from
// crates/sable-core/src/lib.rs with a `#[path]` line and started next to Sable's
// own watchers in accounts.rs.
//
// Sable's core reports reactions only on open timelines (TimelineAggregations),
// so this is a sync handler: it sees every joined room, open or not. The SDK
// hands a handler the decrypted event when sync could decrypt it, so encrypted
// rooms work. A reaction sync couldn't decrypt (its key came later) is
// reported when the SDK's event cache decrypts it: the cache's decryption
// reports name it. It reports every reaction to your messages, however old:
// the UI decides what is live (a pop) and what arrived while echo was closed
// (a marker).
//
// Each report says how long ago the reaction was sent on the server's clock
// (`age_ms`), since this device's clock may be off from the server's: synced
// events carry their age, and the last one tells how far apart the clocks are,
// which dates a reaction decrypted later.

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use futures_util::StreamExt;
use matrix_sdk::RoomState;
use matrix_sdk::event_cache::RedecryptorReport;
use matrix_sdk::executor::{JoinHandleExt, spawn};
use matrix_sdk::ruma::events::reaction::OriginalSyncReactionEvent;
use matrix_sdk::ruma::events::{
    AnySyncMessageLikeEvent, AnySyncTimelineEvent, SyncMessageLikeEvent,
};
use matrix_sdk::ruma::serde::Raw;
use matrix_sdk::ruma::{EventId, MilliSecondsSinceUnixEpoch, OwnedUserId, UserId};
use sable_model::truncate::truncate_graphemes;
use serde_json::{Value, json};

use crate::Core;
use crate::protocol::CoreEvent;
use crate::search::ignored_user_ids;

/// The reacted-to message's excerpt is a preview line; the UI ellipsizes it.
const EXCERPT_BYTES: usize = 120;

/// How far this device's clock runs ahead of the server's, in milliseconds
/// (behind when negative), from the last synced event that carried its age.
struct ServerClock(AtomicI64);

impl ServerClock {
    const UNKNOWN: i64 = i64::MIN;

    const fn new() -> Self {
        Self(AtomicI64::new(Self::UNKNOWN))
    }

    /// An event sync delivered at `now` (this device's clock), sent at
    /// `origin_server_ts` and `age` milliseconds old (the server's clock).
    fn sample(&self, origin_server_ts: i64, age: i64, now: i64) {
        self.0.store(
            now - origin_server_ts.saturating_add(age),
            Ordering::Relaxed,
        );
    }

    /// How long ago, on the server's clock, an event sent at
    /// `origin_server_ts` was, or `None` before any sample.
    fn age(&self, origin_server_ts: i64, now: i64) -> Option<i64> {
        let ahead = self.0.load(Ordering::Relaxed);
        (ahead != Self::UNKNOWN).then(|| now - ahead - origin_server_ts)
    }

    /// A synced event's own age, if it has one, and a sample from it.
    fn sample_raw(&self, raw: &Raw<AnySyncTimelineEvent>, now: i64) -> Option<i64> {
        let origin = raw.get_field::<i64>("origin_server_ts").ok().flatten()?;
        let age = raw
            .get_field::<Value>("unsigned")
            .ok()
            .flatten()
            .and_then(|unsigned| unsigned.get("age").and_then(Value::as_i64))?;
        self.sample(origin, age, now);
        Some(age)
    }
}

fn now_ms() -> i64 {
    i64::from(MilliSecondsSinceUnixEpoch::now().0)
}

impl Core {
    pub(crate) fn echo_watch_reactions(
        self: &Arc<Self>,
        client: &matrix_sdk::Client,
        generation: u64,
    ) {
        let own_user_id = client.user_id().map(ToOwned::to_owned);
        let clock = Arc::new(ServerClock::new());

        // Every synced event with an age keeps the clocks' difference current.
        let handle = client.add_event_handler({
            let clock = clock.clone();
            move |raw: Raw<AnySyncTimelineEvent>| {
                let clock = clock.clone();
                async move {
                    clock.sample_raw(&raw, now_ms());
                }
            }
        });
        self.track_session_handler(client, handle);

        let handle = client.add_event_handler({
            let core = self.clone();
            let own_user_id = own_user_id.clone();
            let clock = clock.clone();
            move |event: OriginalSyncReactionEvent, room: matrix_sdk::Room| {
                let core = core.clone();
                let own_user_id = own_user_id.clone();
                let clock = clock.clone();
                async move {
                    let Some(own) = own_user_id else {
                        return;
                    };
                    let origin = i64::from(event.origin_server_ts.0);
                    let age = event
                        .unsigned
                        .age
                        .map(i64::from)
                        .or_else(|| clock.age(origin, now_ms()));
                    core.echo_report_reaction(generation, &room, &own, &event, age)
                        .await;
                }
            }
        });
        self.track_session_handler(client, handle);

        // Reactions the event cache decrypted after sync, once their keys came.
        let Some(own) = own_user_id else {
            return;
        };
        let core = self.clone();
        let client = client.clone();
        self.track_session_task(
            spawn(async move {
                let mut reports = pin!(client.event_cache().subscribe_to_decryption_reports());
                while let Some(report) = reports.next().await {
                    let Ok(RedecryptorReport::ResolvedUtds { room_id, events }) = report else {
                        continue;
                    };
                    let Some(room) = client.get_room(&room_id) else {
                        continue;
                    };
                    for event_id in events {
                        core.echo_report_decrypted(generation, &room, &own, &event_id, &clock)
                            .await;
                    }
                }
            })
            .abort_on_drop(),
        );
    }

    /// A late-decrypted event, reported if it is a reaction to your message.
    /// Its synced age is stale by now, so the clocks' difference dates it.
    async fn echo_report_decrypted(
        &self,
        generation: u64,
        room: &matrix_sdk::Room,
        own: &UserId,
        event_id: &EventId,
        clock: &ServerClock,
    ) {
        let Ok((cache, _handles)) = room.event_cache().await else {
            return;
        };
        let Ok(Some(found)) = cache.find_event(event_id).await else {
            return;
        };
        let Ok(AnySyncTimelineEvent::MessageLike(AnySyncMessageLikeEvent::Reaction(
            SyncMessageLikeEvent::Original(event),
        ))) = found.raw().deserialize()
        else {
            return;
        };
        let age = clock.age(i64::from(event.origin_server_ts.0), now_ms());
        self.echo_report_reaction(generation, room, own, &event, age)
            .await;
    }

    /// Emits `event` if it is someone's reaction to one of your messages.
    async fn echo_report_reaction(
        &self,
        generation: u64,
        room: &matrix_sdk::Room,
        own: &UserId,
        event: &OriginalSyncReactionEvent,
        age: Option<i64>,
    ) {
        if event.sender == own || room.state() != RoomState::Joined {
            return;
        }
        if ignored_user_ids(&room.client())
            .await
            .contains(&event.sender)
        {
            return;
        }
        let target = &event.content.relates_to.event_id;
        let Ok(found) = room.load_or_fetch_event(target, None).await else {
            return;
        };
        let raw = found.raw();
        let sender = raw.get_field::<OwnedUserId>("sender").ok().flatten();
        let redacted = raw
            .get_field::<Value>("unsigned")
            .ok()
            .flatten()
            .is_some_and(|unsigned| unsigned.get("redacted_because").is_some());
        if sender.as_deref() != Some(own) || redacted {
            return;
        }
        let event_type = raw
            .get_field::<String>("type")
            .ok()
            .flatten()
            .unwrap_or_default();
        let content = raw
            .get_field::<Value>("content")
            .ok()
            .flatten()
            .unwrap_or(Value::Null);
        self.emit_if_current(
            generation,
            CoreEvent::Echo {
                event: json!({
                    "kind": "reaction_to_own",
                    "room_id": room.room_id(),
                    "sender": event.sender,
                    "key": event.content.relates_to.key,
                    "target_event_id": target,
                    "excerpt": excerpt(&event_type, &content),
                    "origin_server_ts": event.origin_server_ts.0,
                    "age_ms": age,
                }),
            },
        );
    }
}

/// A short line for the reacted-to message: its text, or what it was.
fn excerpt(event_type: &str, content: &Value) -> String {
    let body = content.get("body").and_then(Value::as_str).unwrap_or("");
    let label = match event_type {
        "m.sticker" => Some("a sticker"),
        "m.room.encrypted" => Some("your message"),
        "m.poll.start" | "org.matrix.msc3381.poll.start" => Some("a poll"),
        _ => match content.get("msgtype").and_then(Value::as_str) {
            Some("m.image") => Some("an image"),
            Some("m.video") => Some("a video"),
            Some("m.audio") => Some("an audio clip"),
            Some("m.file") => Some("a file"),
            Some("m.location") => Some("a location"),
            _ => None,
        },
    };
    if let Some(label) = label {
        return label.to_owned();
    }
    let text = without_reply_fallback(body)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return "your message".to_owned();
    }
    let cut = truncate_graphemes(&text, EXCERPT_BYTES);
    if cut.len() < text.len() {
        format!("{cut}…")
    } else {
        text
    }
}

/// Older clients quote the replied-to message as "> " lines before a reply.
fn without_reply_fallback(body: &str) -> &str {
    if !body.starts_with("> ") {
        return body;
    }
    body.split_once("\n\n").map_or(body, |(_, rest)| rest)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::sync::Arc;

    use matrix_sdk::ruma::{event_id, room_id, user_id};
    use matrix_sdk::test_utils::mocks::MatrixMockServer;
    use matrix_sdk_test::JoinedRoomBuilder;
    use matrix_sdk_test::event_factory::EventFactory;
    use matrix_sdk_ui::sync_service::SyncService;
    use serde_json::{Value, json};

    use super::{ServerClock, excerpt, now_ms};
    use crate::Core;
    use crate::protocol::CoreEvent;
    use crate::session::Session;
    use crate::store::MemorySessionStore;

    #[test]
    fn an_excerpt_is_the_text_or_what_the_message_was() {
        assert_eq!(
            excerpt(
                "m.room.message",
                &json!({"msgtype": "m.text", "body": "hello\n  there"})
            ),
            "hello there"
        );
        assert_eq!(
            excerpt(
                "m.room.message",
                &json!({"msgtype": "m.image", "body": "cat.png"})
            ),
            "an image"
        );
        assert_eq!(excerpt("m.sticker", &json!({"body": "wave"})), "a sticker");
        assert_eq!(excerpt("m.room.encrypted", &json!({})), "your message");
        assert_eq!(
            excerpt(
                "m.room.message",
                &json!({"msgtype": "m.text", "body": "> <@bob:x> hi\n\nmy reply"})
            ),
            "my reply"
        );
        let long = "word ".repeat(60);
        let cut = excerpt(
            "m.room.message",
            &json!({"msgtype": "m.text", "body": long}),
        );
        assert!(cut.ends_with('…'));
        assert!(cut.len() <= super::EXCERPT_BYTES + '…'.len_utf8());
    }

    #[test]
    fn the_server_clock_dates_events_by_the_servers_time() {
        let clock = ServerClock::new();
        assert_eq!(clock.age(1_000, 5_000), None);
        // Sent at 1_000 and 500 ms old when this device's clock read 601_500:
        // the device runs ten minutes ahead.
        clock.sample(1_000, 500, 601_500);
        assert_eq!(clock.age(1_000, 601_500), Some(500));
        assert_eq!(clock.age(10_000, 615_000), Some(5_000));
    }

    #[tokio::test]
    async fn a_reaction_decrypted_after_sync_is_reported_by_the_servers_clock() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        let own = client.user_id().unwrap().to_owned();
        let bob = user_id!("@bob:example.org");
        let room_id = room_id!("!late:example.org");
        let mine = event_id!("$mine");
        let reaction = event_id!("$reaction");
        let factory = EventFactory::new().room(room_id);
        // This device's clock runs ten minutes ahead of the server's, and the
        // reaction was sent two seconds ago by the server's.
        let ahead = 600_000;
        let sent = now_ms() - ahead - 2_000;
        server.mock_room_state_encryption().plain().mount().await;
        server
            .sync_room(
                &client,
                JoinedRoomBuilder::new(room_id)
                    .add_timeline_event(factory.text_msg("my words").sender(&*own).event_id(mine))
                    .add_timeline_event(
                        factory
                            .reaction(mine, "🎉")
                            .sender(bob)
                            .event_id(reaction)
                            .server_ts(u64::try_from(sent).unwrap()),
                    ),
            )
            .await;
        let room = client.get_room(room_id).unwrap();

        let (core, mut events) = Core::new(
            "echo-reactions-late-test",
            Box::new(MemorySessionStore::default()),
        );
        let clock = ServerClock::new();
        clock.sample(0, 0, ahead);

        // Not a reaction: nothing.
        core.echo_report_decrypted(1, &room, &own, mine, &clock)
            .await;
        events.try_recv().unwrap_err();

        core.echo_report_decrypted(1, &room, &own, reaction, &clock)
            .await;
        let Ok(CoreEvent::Echo { event }) = events.try_recv() else {
            panic!("the decrypted reaction is reported");
        };
        assert_eq!(event["key"], "🎉");
        assert_eq!(event["origin_server_ts"], sent);
        let age = event["age_ms"].as_i64().unwrap();
        assert!((2_000..32_000).contains(&age), "age {age}");
    }

    #[tokio::test]
    async fn a_reaction_to_your_message_is_reported_and_others_are_not() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        let own = client.user_id().unwrap().to_owned();
        let bob = user_id!("@bob:example.org");
        let room_id = room_id!("!reactions:example.org");
        let mine = event_id!("$mine");
        let theirs = event_id!("$theirs");
        let factory = EventFactory::new().room(room_id);
        server.mock_room_state_encryption().plain().mount().await;
        server
            .sync_room(
                &client,
                JoinedRoomBuilder::new(room_id)
                    .add_timeline_event(factory.text_msg("my words").sender(&*own).event_id(mine))
                    .add_timeline_event(factory.text_msg("bob's").sender(bob).event_id(theirs)),
            )
            .await;
        for (id, sender, body) in [(mine, &*own, "my words"), (theirs, bob, "bob's")] {
            server
                .mock_room_event()
                .match_event_id()
                .ok(factory
                    .text_msg(body)
                    .sender(sender)
                    .event_id(id)
                    .into_event())
                .mount()
                .await;
        }

        let (core, mut events) = Core::new(
            "echo-reactions-test",
            Box::new(MemorySessionStore::default()),
        );
        *core.session.write().await = Some(Session {
            account_id: "test".to_owned(),
            sync_service: Arc::new(SyncService::builder(client.clone()).build().await.unwrap()),
            client: client.clone(),
            homeserver: server.server().uri(),
            oauth: false,
        });
        // A new Core's first session is generation 1, as in Sable's watcher tests.
        core.echo_watch_reactions(&client, 1);

        server
            .sync_room(
                &client,
                JoinedRoomBuilder::new(room_id)
                    // Your own reaction, and one to someone else's message: neither counts.
                    .add_timeline_event(factory.reaction(mine, "🙂").sender(&*own))
                    .add_timeline_event(factory.reaction(theirs, "😂").sender(bob))
                    .add_timeline_event(
                        factory
                            .reaction(mine, "👍")
                            .sender(bob)
                            .server_ts(1_234_u64)
                            .age(2_000),
                    ),
            )
            .await;

        let reported = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                if let Some(CoreEvent::Echo { event }) = events.recv().await {
                    return event;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(
            reported,
            json!({
                "kind": "reaction_to_own",
                "room_id": room_id,
                "sender": bob,
                "key": "👍",
                "target_event_id": mine,
                "excerpt": "my words",
                "origin_server_ts": 1_234,
                // The event's own age, from the server.
                "age_ms": 2_000,
            })
        );
        while let Ok(event) = events.try_recv() {
            assert!(
                !matches!(event, CoreEvent::Echo { .. }),
                "only one reaction counts: {:?}",
                serde_json::to_value(&event).unwrap_or(Value::Null)
            );
        }
    }
}
