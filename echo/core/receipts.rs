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

use matrix_sdk::{
    Room,
    room::Receipts,
    ruma::{
        EventId, OwnedEventId,
        api::client::receipt::create_receipt::v3::ReceiptType,
        events::receipt::{ReceiptThread, ReceiptType as StoredReceiptType},
    },
};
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

/// Sends the read receipt for `event_id`, then the fully-read marker when `fully_read` (main
/// timeline only, as Sable did). On the main timeline the receipt is unthreaded; in a thread it is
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
    if moves_forward(room, &receipt_type, &event_id).await {
        room.send_single_receipt(receipt_type, thread, event_id.clone())
            .await?;
    } else {
        room.set_unread_flag(false).await?;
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
}
