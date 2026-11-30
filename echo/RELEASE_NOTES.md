<!-- Notes for the release being cut; echo/release-electron.sh reads this. -->

echo 1.8.0 fixes rooms that stayed unread after you read them, and marks voice rooms in the room list.

- Rooms you've read now stay read. Before, a room could keep an unread count in echo even after you'd read it, while other apps showed it as read. Rooms already stuck that way clear the next time you open them.
- Reading a room's main conversation also marks earlier thread replies in it as read, on every device and app.
- Voice rooms show a phone icon in the room list.
