//! echo: read receipts from the main timeline are unthreaded.
//!
//! Sable's live timeline hides threaded events, so the SDK tags its receipts `thread=main`. When
//! the SDK counts a room's unread messages it takes a stored unthreaded receipt before a
//! main-thread one, however old (matrix-sdk `event_cache/caches/read_receipts.rs`,
//! `stored_receipt_event_for_user`). Anyone who had ever sent an unthreaded receipt in a room,
//! from echo's "Mark as read" or another client, kept seeing messages there as unread after
//! reading them, while the server and other clients counted the room as read. An unthreaded
//! receipt is what every client reads, so the room's read state is the same everywhere.
//!
//! Hooked into Sable's `MarkReadParams` (`crates/sable-core/src/api/timeline.rs`). Thread views
//! keep their threaded receipts. The receipt goes to the room directly: the timeline only sends
//! the thread it infers. Going around the timeline also goes around its check that a receipt only
//! moves forward (matrix-sdk-ui `TimelineController::should_send_receipt`), so `moves_forward`
//! does the same check here: a receipt at or before the one the room holds for you is not sent.
//! Synapse ignores such a receipt anyway, but other servers might not.
//!
//! The count can also miss a receipt the server already has: the SDK counts from the last receipt
//! it matched, and only a newer one from sync moves it. Sending the same receipt again changes
//! nothing on the server, so nothing comes back and the room stays unread however often you open
//! it. `mark_read` then also sends a `thread=main` receipt for the same event (`count_is_stuck`):
//! the server keeps those apart, so it is new there, comes back through sync and is counted.
//!
//! Events the timeline doesn't show can notify too, so reading the last shown message covers the
//! hidden ones after it, up to the first thread reply (`past_hidden_events`).

use matrix_sdk::{
    Room,
    room::Receipts,
    ruma::{
        EventId, OwnedEventId,
        api::client::receipt::create_receipt::v3::ReceiptType,
        events::{
            fully_read::FullyReadEventContent,
            receipt::{ReceiptThread, ReceiptType as StoredReceiptType},
        },
    },
};
use matrix_sdk_common::serde_helpers::extract_thread_root;
use matrix_sdk_ui::Timeline;

/// The thread a read receipt for an event in `thread_root` (`None`: the main timeline) is for.
pub(crate) const fn receipt_thread(thread_root: Option<&OwnedEventId>) -> Option<ReceiptThread> {
    match thread_root {
        None => Some(ReceiptThread::Unthreaded),
        Some(_) => None,
    }
}

/// Whether an unthreaded `receipt_type` receipt for `event_id` would move your receipt forward, as
/// the SDK's timeline decides for its own: no when the receipt the room holds for you is that
/// event or a later one. A private receipt is checked against both your public and private ones,
/// since one behind the other means nothing. When either event's place in the room is unknown,
/// it is sent and the server decides.
pub(crate) async fn moves_forward(
    room: &Room,
    receipt_type: &ReceiptType,
    event_id: &EventId,
) -> bool {
    let held: &[StoredReceiptType] = match receipt_type {
        ReceiptType::Read => &[StoredReceiptType::Read],
        ReceiptType::ReadPrivate => &[StoredReceiptType::Read, StoredReceiptType::ReadPrivate],
        _ => return true,
    };
    let mut current = Vec::new();
    for kind in held {
        if let Ok(Some((held_event, _))) = room
            .load_user_receipt(kind.clone(), &ReceiptThread::Unthreaded, room.own_user_id())
            .await
        {
            current.push(held_event);
        }
    }
    if current.is_empty() {
        return true;
    }
    if current.iter().any(|held_event| held_event == event_id) {
        return false;
    }
    let Ok((cache, _handles)) = room.event_cache().await else {
        return true;
    };
    let Ok(events) = cache.events().await else {
        return true;
    };
    let place = |id: &EventId| events.iter().position(|event| event.event_id() == Some(id));
    let Some(target) = place(event_id) else {
        return true;
    };
    !current
        .iter()
        .any(|held_event| place(held_event).is_some_and(|at| at >= target))
}

/// The event a receipt for `event_id` goes on. When `event_id` is the last one the timeline shows,
/// that is the newest hidden event after it, but never past a thread reply: the receipt is
/// unthreaded, so it would mark that reply read too. Otherwise it is `event_id`.
async fn past_hidden_events(timeline: &Timeline, event_id: &EventId) -> OwnedEventId {
    hidden_tail(timeline, event_id)
        .await
        .unwrap_or_else(|| event_id.to_owned())
}

async fn hidden_tail(timeline: &Timeline, event_id: &EventId) -> Option<OwnedEventId> {
    // Taken before the items: a message arriving in between is then the last shown one, so it
    // stays unread.
    let latest = timeline.latest_event_id().await?;
    let last_shown = timeline
        .items()
        .await
        .iter()
        .rev()
        .find_map(|item| item.as_event()?.event_id().map(ToOwned::to_owned))?;
    if last_shown != event_id || latest == event_id {
        return None;
    }
    let (cache, _handles) = timeline.room().event_cache().await.ok()?;
    let events = cache.events().await.ok()?;
    let place = |id: &EventId| events.iter().position(|event| event.event_id() == Some(id));
    // Up to `latest` only: the cache can hold a newer message the timeline hasn't shown yet.
    events
        .get(place(event_id)? + 1..=place(&latest)?)?
        .iter()
        .take_while(|event| extract_thread_root(event.raw()).is_none())
        .filter_map(|event| event.event_id().map(ToOwned::to_owned))
        .last()
}

/// Whether the room still counts as unread although you had already read it up to `event_id`, its
/// latest message: `held_back` says the room holds a receipt for it or a later event; otherwise
/// the fully-read marker, which your other devices move too, is on it.
async fn count_is_stuck(room: &Room, event_id: &EventId, held_back: bool) -> bool {
    if room.num_unread_messages() == 0
        && room.num_unread_notifications() == 0
        && room.num_unread_mentions() == 0
    {
        return false;
    }
    held_back
        || room
            .account_data_static::<FullyReadEventContent>()
            .await
            .ok()
            .flatten()
            .and_then(|raw| raw.deserialize().ok())
            .is_some_and(|marker| marker.content.event_id == event_id)
}

/// Sends the read receipt for `event_id`, then the fully-read marker when `fully_read` (main
/// timeline only, as Sable did). On the main timeline the receipt is unthreaded and covers hidden
/// events after the last shown one (`past_hidden_events`); in a thread it is
/// the timeline's own threaded receipt, and is not sent when it wouldn't move forward
/// (`moves_forward`); the room's unread flag is cleared either way, as the SDK does.
pub(crate) async fn mark_read(
    timeline: &Timeline,
    receipt_type: ReceiptType,
    event_id: OwnedEventId,
    thread_root: Option<&OwnedEventId>,
    fully_read: bool,
) -> matrix_sdk::Result<()> {
    let Some(thread) = receipt_thread(thread_root) else {
        return timeline
            .send_single_receipt(receipt_type, event_id)
            .await
            .map(drop);
    };
    let room = timeline.room();
    let target = past_hidden_events(timeline, &event_id).await;
    let forward = moves_forward(room, &receipt_type, &target).await;
    let stuck = fully_read && count_is_stuck(room, &event_id, !forward).await;
    if forward {
        room.send_single_receipt(receipt_type.clone(), thread, target.clone())
            .await?;
    } else {
        room.set_unread_flag(false).await?;
    }
    if stuck {
        tracing::info!(forward, "the room was read but still counts as unread");
        // Best effort: a failure here must not hold back the fully-read marker.
        if let Err(error) = room
            .send_single_receipt(receipt_type, ReceiptThread::Main, target)
            .await
        {
            tracing::warn!("the main-thread receipt for a stuck count failed: {error}");
        }
    }
    if fully_read {
        timeline
            .send_multiple_receipts(Receipts::new().fully_read_marker(event_id))
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{event_id, owned_event_id, room_id};
    use matrix_sdk::test_utils::mocks::MatrixMockServer;
    use matrix_sdk_test::{ALICE, JoinedRoomBuilder, event_factory::EventFactory};
    use matrix_sdk_ui::timeline::RoomExt;
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, ResponseTemplate};

    use super::*;

    #[test]
    fn the_main_timeline_reads_unthreaded_and_a_thread_keeps_its_own() {
        assert_eq!(receipt_thread(None), Some(ReceiptThread::Unthreaded));
        assert_eq!(receipt_thread(Some(&owned_event_id!("$root"))), None);
    }

    /// A room with `$one`, `$two` and `$three` from Alice, and your unthreaded receipt on `$two`
    /// (public or private) when `held` says so.
    async fn room_with_receipt(server: &MatrixMockServer, held: Option<StoredReceiptType>) -> Room {
        let client = server.client_builder().build().await;
        let me = client
            .user_id()
            .expect("the mock client is logged in")
            .to_owned();
        let room_id = room_id!("!guard:example.org");
        let factory = EventFactory::new().room(room_id).sender(*ALICE);
        let mut room = JoinedRoomBuilder::new(room_id).add_timeline_bulk(
            ["$one", "$two", "$three"].map(|id| {
                factory
                    .text_msg(id)
                    .event_id(<&EventId>::try_from(id).expect("an event ID"))
                    .into_raw()
            }),
        );
        if let Some(kind) = held {
            room = room.add_receipt(
                factory
                    .read_receipts()
                    .add(event_id!("$two"), &me, kind, ReceiptThread::Unthreaded)
                    .into_event(),
            );
        }
        server.mock_room_state_encryption().plain().mount().await;
        server.sync_room(&client, room).await;
        client.get_room(room_id).expect("the synced room")
    }

    #[tokio::test]
    async fn a_receipt_only_moves_forward() {
        let server = MatrixMockServer::new().await;
        let room = room_with_receipt(&server, Some(StoredReceiptType::Read)).await;

        assert!(!moves_forward(&room, &ReceiptType::Read, event_id!("$one")).await);
        assert!(!moves_forward(&room, &ReceiptType::Read, event_id!("$two")).await);
        assert!(moves_forward(&room, &ReceiptType::Read, event_id!("$three")).await);
        // A private receipt behind the public one means nothing either.
        assert!(!moves_forward(&room, &ReceiptType::ReadPrivate, event_id!("$one")).await);
        assert!(moves_forward(&room, &ReceiptType::ReadPrivate, event_id!("$three")).await);
        // An event the room doesn't hold: the server decides.
        assert!(moves_forward(&room, &ReceiptType::Read, event_id!("$elsewhere")).await);
    }

    #[tokio::test]
    async fn a_private_receipt_guards_the_next_private_one() {
        let server = MatrixMockServer::new().await;
        let room = room_with_receipt(&server, Some(StoredReceiptType::ReadPrivate)).await;

        assert!(!moves_forward(&room, &ReceiptType::ReadPrivate, event_id!("$one")).await);
        assert!(moves_forward(&room, &ReceiptType::ReadPrivate, event_id!("$three")).await);
        // A public receipt isn't held back by a private one, as in the SDK.
        assert!(moves_forward(&room, &ReceiptType::Read, event_id!("$one")).await);
    }

    #[tokio::test]
    async fn with_no_receipt_any_event_moves_forward() {
        let server = MatrixMockServer::new().await;
        let room = room_with_receipt(&server, None).await;

        assert!(moves_forward(&room, &ReceiptType::Read, event_id!("$one")).await);
    }

    /// Marks `event_id` read on the room's main timeline and returns the receipts sent.
    async fn receipts_sent_for(event_id: &EventId) -> Vec<(String, serde_json::Value)> {
        let server = MatrixMockServer::new().await;
        let room = room_with_receipt(&server, Some(StoredReceiptType::Read)).await;
        Mock::given(method("POST"))
            .and(path_regex(r"/receipt/m\.read/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .mount(server.server())
            .await;
        let timeline = room.timeline().await.expect("a timeline");

        mark_read(
            &timeline,
            ReceiptType::Read,
            event_id.to_owned(),
            None,
            false,
        )
        .await
        .expect("marking read succeeds");

        server
            .server()
            .received_requests()
            .await
            .expect("wiremock records requests")
            .iter()
            .filter(|request| request.url.path().contains("/receipt/"))
            .map(|request| {
                (
                    request.url.path().to_owned(),
                    serde_json::from_slice(&request.body).expect("a receipt body"),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn the_main_timeline_sends_a_forward_receipt_unthreaded_and_holds_back_an_older_one() {
        let sent = receipts_sent_for(event_id!("$three")).await;
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].0.ends_with("/m.read/$three"), "{sent:?}");
        assert!(sent[0].1.get("thread_id").is_none(), "{sent:?}");

        let sent = receipts_sent_for(event_id!("$one")).await;
        assert!(sent.is_empty(), "{sent:?}");
    }

    /// A room where Alice mentions you in `$mention`, starts a thread on `$root`, says `$last` and
    /// then replies in the thread (`$reply`), with `receipts` synced afterwards.
    async fn mentioned_room(
        server: &MatrixMockServer,
        receipts: &[(&EventId, &matrix_sdk::ruma::UserId, ReceiptThread)],
    ) -> Room {
        let client = server
            .client_builder()
            .on_builder(|builder| builder.with_threading_support(crate::session::THREADING_SUPPORT))
            .build()
            .await;
        let me = client
            .user_id()
            .expect("the mock client is logged in")
            .to_owned();
        let room_id = room_id!("!stuck:example.org");
        let factory = EventFactory::new().room(room_id).sender(*ALICE);
        let rules = matrix_sdk::ruma::push::Ruleset::server_default(&me);
        let joined = JoinedRoomBuilder::new(room_id)
            .add_state_event(factory.member(&me))
            .add_state_event(factory.default_power_levels())
            .add_timeline_bulk([
                factory
                    .text_msg("hey")
                    .mentions(matrix_sdk::ruma::events::Mentions::with_user_ids([
                        me.clone()
                    ]))
                    .event_id(event_id!("$mention"))
                    .into_raw(),
                factory
                    .text_msg("root")
                    .event_id(event_id!("$root"))
                    .into_raw(),
                factory
                    .text_msg("last")
                    .event_id(event_id!("$last"))
                    .into_raw(),
                factory
                    .text_msg("reply")
                    .in_thread(event_id!("$root"), event_id!("$root"))
                    .event_id(event_id!("$reply"))
                    .into_raw(),
            ]);
        server.mock_room_state_encryption().plain().mount().await;
        server
            .mock_sync()
            .ok_and_run(&client, |builder| {
                builder.add_global_account_data(factory.push_rules(rules));
                builder.add_joined_room(joined);
            })
            .await;
        let mut content = factory.read_receipts();
        for (event_id, user, thread) in receipts {
            content = content.add(event_id, user, StoredReceiptType::Read, thread.clone());
        }
        server
            .sync_room(
                &client,
                JoinedRoomBuilder::new(room_id).add_receipt(content.into_event()),
            )
            .await;
        client.get_room(room_id).expect("the synced room")
    }

    /// Reads `room` up to `$last`, its latest main message, and returns each receipt's event and
    /// thread (`None`: unthreaded).
    async fn read_to_last(server: &MatrixMockServer, room: &Room) -> Vec<(String, Option<String>)> {
        read_to(server, room, event_id!("$last")).await
    }

    async fn read_to(
        server: &MatrixMockServer,
        room: &Room,
        event_id: &EventId,
    ) -> Vec<(String, Option<String>)> {
        Mock::given(method("POST"))
            .and(path_regex(r"/(receipt/m\.read/|read_markers$)"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .mount(server.server())
            .await;
        let timeline = room
            .timeline_builder()
            .with_focus(matrix_sdk_ui::timeline::TimelineFocus::Live {
                hide_threaded_events: true,
            })
            .build()
            .await
            .expect("a timeline");
        mark_read(
            &timeline,
            ReceiptType::Read,
            event_id.to_owned(),
            None,
            true,
        )
        .await
        .expect("marking read succeeds");
        server
            .server()
            .received_requests()
            .await
            .expect("wiremock records requests")
            .iter()
            .filter_map(|request| {
                let (_, event_id) = request.url.path().split_once("/receipt/m.read/")?;
                let body: serde_json::Value =
                    serde_json::from_slice(&request.body).expect("a receipt body");
                Some((
                    event_id.to_owned(),
                    body["thread_id"].as_str().map(ToOwned::to_owned),
                ))
            })
            .collect()
    }

    fn me() -> &'static matrix_sdk::ruma::UserId {
        matrix_sdk::ruma::user_id!("@example:localhost")
    }

    #[tokio::test]
    async fn a_count_that_missed_your_receipt_gets_a_main_one_which_clears_it() {
        let server = MatrixMockServer::new().await;
        // The SDK holds this receipt but can't count from it: the room's count skips threads.
        let room = mentioned_room(
            &server,
            &[(event_id!("$reply"), me(), ReceiptThread::Unthreaded)],
        )
        .await;
        assert_eq!(room.num_unread_mentions(), 1);

        let sent = read_to_last(&server, &room).await;
        assert_eq!(sent, [("$last".to_owned(), Some("main".to_owned()))]);

        let factory = EventFactory::new().room(room.room_id()).sender(*ALICE);
        server
            .sync_room(
                &room.client(),
                JoinedRoomBuilder::new(room.room_id()).add_receipt(
                    factory
                        .read_receipts()
                        .add(
                            event_id!("$last"),
                            me(),
                            StoredReceiptType::Read,
                            ReceiptThread::Main,
                        )
                        .into_event(),
                ),
            )
            .await;
        assert_eq!(room.num_unread_messages(), 0);
        assert_eq!(room.num_unread_mentions(), 0);
    }

    #[tokio::test]
    async fn your_receipt_beside_a_threaded_one_is_missed_and_gets_a_main_one() {
        let server = MatrixMockServer::new().await;
        let room = mentioned_room(
            &server,
            &[
                (
                    event_id!("$last"),
                    *ALICE,
                    ReceiptThread::Thread(owned_event_id!("$root")),
                ),
                (event_id!("$last"), me(), ReceiptThread::Unthreaded),
            ],
        )
        .await;
        assert_eq!(room.num_unread_mentions(), 1);

        let sent = read_to_last(&server, &room).await;
        assert_eq!(sent, [("$last".to_owned(), Some("main".to_owned()))]);
    }

    #[tokio::test]
    async fn a_receipt_that_never_arrived_is_told_by_the_fully_read_marker() {
        let server = MatrixMockServer::new().await;
        let room = mentioned_room(
            &server,
            &[(event_id!("$mention"), me(), ReceiptThread::Unthreaded)],
        )
        .await;
        let factory = EventFactory::new().room(room.room_id()).sender(*ALICE);
        server
            .sync_room(
                &room.client(),
                JoinedRoomBuilder::new(room.room_id())
                    .add_account_data(factory.fully_read(event_id!("$last"))),
            )
            .await;
        assert_eq!(room.num_unread_messages(), 2);

        let sent = read_to_last(&server, &room).await;
        assert_eq!(
            sent,
            [
                ("$last".to_owned(), None),
                ("$last".to_owned(), Some("main".to_owned())),
            ]
        );
    }

    #[tokio::test]
    async fn an_ordinary_read_sends_only_the_unthreaded_receipt() {
        let server = MatrixMockServer::new().await;
        let room = mentioned_room(
            &server,
            &[(event_id!("$mention"), me(), ReceiptThread::Unthreaded)],
        )
        .await;

        let sent = read_to_last(&server, &room).await;
        assert_eq!(sent, [("$last".to_owned(), None)]);
    }

    #[tokio::test]
    async fn a_room_counted_as_read_sends_nothing_again() {
        let server = MatrixMockServer::new().await;
        let room = mentioned_room(
            &server,
            &[(event_id!("$last"), me(), ReceiptThread::Unthreaded)],
        )
        .await;
        assert_eq!(room.num_unread_messages(), 0);

        assert!(read_to_last(&server, &room).await.is_empty());
    }

    /// Syncs an event of a type the timeline doesn't show into `room`.
    async fn sync_hidden_event(server: &MatrixMockServer, room: &Room) {
        let hidden = matrix_sdk::ruma::serde::Raw::<
            matrix_sdk::ruma::events::AnySyncTimelineEvent,
        >::from_json_string(
            serde_json::json!({
                "type": "org.example.hidden",
                "event_id": "$hidden",
                "sender": "@alice:example.org",
                "origin_server_ts": 9,
                "content": {},
            })
            .to_string(),
        )
        .expect("a hidden event");
        server
            .sync_room(
                &room.client(),
                JoinedRoomBuilder::new(room.room_id()).add_timeline_event(hidden),
            )
            .await;
    }

    #[tokio::test]
    async fn reading_the_last_shown_message_covers_the_hidden_events_after_it() {
        let server = MatrixMockServer::new().await;
        let room = room_with_receipt(&server, Some(StoredReceiptType::Read)).await;
        sync_hidden_event(&server, &room).await;

        let sent = read_to(&server, &room, event_id!("$three")).await;
        assert_eq!(sent, [("$hidden".to_owned(), None)]);
    }

    #[tokio::test]
    async fn reading_an_earlier_message_leaves_what_follows_unread() {
        let server = MatrixMockServer::new().await;
        let room = room_with_receipt(&server, None).await;
        sync_hidden_event(&server, &room).await;

        let sent = read_to(&server, &room, event_id!("$two")).await;
        assert_eq!(sent, [("$two".to_owned(), None)]);
    }

    #[tokio::test]
    async fn an_unread_thread_reply_is_not_read_with_the_hidden_events_after_it() {
        let server = MatrixMockServer::new().await;
        // Main timeline: `$last` is the last shown; `$reply`, in a thread, came after it.
        let room = mentioned_room(
            &server,
            &[(event_id!("$mention"), me(), ReceiptThread::Unthreaded)],
        )
        .await;
        sync_hidden_event(&server, &room).await;

        let sent = read_to_last(&server, &room).await;
        assert_eq!(sent, [("$last".to_owned(), None)]);
    }
}
