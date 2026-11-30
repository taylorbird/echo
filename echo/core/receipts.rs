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
//! the thread it infers. Synapse ignores a receipt older than the one it holds for that thread
//! (`synapse/storage/databases/main/receipts.py`), so this never moves the room's receipt back.

use matrix_sdk::{
    room::Receipts,
    ruma::{
        OwnedEventId, api::client::receipt::create_receipt::v3::ReceiptType,
        events::receipt::ReceiptThread,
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

/// Sends the read receipt for `event_id`, then the fully-read marker when `fully_read` (main
/// timeline only, as Sable did). On the main timeline the receipt is unthreaded; in a thread it is
/// the timeline's own threaded receipt.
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
    timeline
        .room()
        .send_single_receipt(receipt_type, thread, event_id.clone())
        .await?;
    if fully_read {
        timeline
            .send_multiple_receipts(Receipts::new().fully_read_marker(event_id))
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::owned_event_id;

    use super::*;

    #[test]
    fn the_main_timeline_reads_unthreaded_and_a_thread_keeps_its_own() {
        assert_eq!(receipt_thread(None), Some(ReceiptThread::Unthreaded));
        assert_eq!(receipt_thread(Some(&owned_event_id!("$root"))), None);
    }
}
