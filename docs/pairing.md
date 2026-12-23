# QR pairing: server setup

`marea_auth::pairing` and `marea_ui::pairing` sign a browser in by having a
signed-in phone hand it the session through a PocketBase "mailbox" record.
The crypto (an X25519 sealed box) keeps the session confidential from the
server. **Who may create, read and fill a mailbox is up to the collection's
API rules**, and the rules decide how safe pairing is.

## Collection

One collection per app, named by `PairingConfig::mailbox_collection`
(conventionally `pairing_mailboxes`):

| Field | Type | Notes |
|---|---|---|
| `code` | text, required, unique | 8 chars from `ABCDEFGHJKMNPQRSTUVWXYZ23456789` |
| `pubkey` | text, required | base64 X25519 public key of the browser tab |
| `payload` | text | empty until the phone fills it with the sealed session |

## API rules

| Rule | Value | Why |
|---|---|---|
| List / Search | `""` (public) | The browser has no session yet and looks its mailbox up by code (marea asks for `perPage=1`). |
| View | `""` (public) | Same. |
| Create | `""` (public) | The browser creates the mailbox before anyone is signed in. |
| **Update** | `@request.auth.id != "" && payload = ""` | Only a **signed-in** user can fill a mailbox, and only once. marea's phone side sends its token (`fill_pairing_mailbox_as`). Without this rule anyone who learns a code can push a session for an account *they* control into the victim's browser. |
| Delete | `@request.auth.id != ""` | The browser deletes the mailbox with the session it was just handed. |

Also:

- **Expire mailboxes.** A cron (or PocketBase hook) deleting records older
  than `PairingConfig::ttl_secs` keeps the collection small and spent codes
  unusable.
- **Rate-limit** the collection's create and list endpoints (PocketBase ≥
  0.23 has built-in rate limits) so codes cannot be enumerated.

## What the client checks

- The phone refuses any scanned code that `generate_code` could not have
  produced (`is_valid_code`), and checks that the mailbox's `pubkey` matches
  the QR's before sealing anything.
- The browser refreshes the handed-over session against the server before
  signing in. A token the server rejects fails the pairing, and the browser
  ends up with a token of its own.
- Users should still see who they are signed in as afterwards. Show the
  account's email on the first screen after pairing.
