# rebyte_peer

**Zone:** `/crates` · **Role:** `net`

Sends the signed operation log (all shared project data, see [oplog](/crates/rebyte_storage/src/oplog/README.md)) between contributors' machines, and runs the relay they connect through. It is the only crate that links `iroh` and `iroh-relay`; it depends on `rebyte_storage` only.

## How it works

- **Identity.** Each machine's endpoint id is the public half of its peer key (`.rebyte/config/peer.key`), the same Ed25519 key that signs its operations. A connection therefore proves which member is on the other end.
- **No third parties.** The endpoint uses iroh's `Minimal` preset: no n0 DNS or pkarr address lookup, and a relay map holding only the project's relay from `peer.json` (or no relay at all). Direct addresses come from tickets; iroh learns and hole-punches further paths through the relay.
- **Relay.** `RelayServer` is iroh-relay's server run as a library inside `rebyte` (`rebyte relay`, or the daemon's `serve_relay` setting). It serves plain HTTP: relayed packets are already end-to-end encrypted by QUIC, and the relay handshake proves each client's key.
- **Sync protocol** (ALPN `rebyte/oplog-sync/1`, one bidirectional stream, length-prefixed postcard frames):
  1. Both sides send `Hello` with their version vector (highest `seq` per author).
  2. Each side sends the operations the other lacks (`ops_after`), in apply order, in batches of 2,000, then `Idle`.
  3. The receiver applies each batch with `insert_remote`, which checks every signature and sequence.
  4. A live session (daemon to daemon) sends again on every local change. A one-shot session (a CLI process) finishes its stream and reads until the other side has finished too. A probe stops after `Hello`.
- **Who may do what.** Rights come from the local log: an active member may read and write; anyone else is refused at connect time. The one exception is joining: while a machine's log holds no members at all, it accepts operations from the inviter named in its `peer.json` (written by `rebyte peer join` from the ticket). The rules in the log still judge every operation.
- **Invitations.** The owner adds the invitee's key with a `peer.add` operation first, then prints a ticket (inviter id, invitee id, relay URL, direct addresses). The ticket carries no secret: only the holder of the invitee's private key can connect as the invitee.
- **Daemon node.** `Node` accepts members, dials every active member it has no session with (every 15 s), polls the log every 500 ms for operations written by other processes, and writes a `NodeStatus` file for `rebyte peer status`.
- **Settings** live in `.rebyte/config/peer.json` (`PeerConfig`): `relay_url`, `port`, `serve_relay`, `inviter`, `addresses`. Never tracked.

## Layout

- **`core/`**: Narrow `LogAccess` trait + membership rules (`access.rs`), machine-local `.rebyte/config/peer.json` (`config.rs`), and join tickets (`ticket.rs`).
- **`transport/`**: Length-prefixed postcard wire framing (`wire.rs`), minimal iroh endpoint setup (`endpoint.rs`), and embedded iroh relay server (`relay.rs`).
- **`sync/`**: Per-peer sync session protocol (`session.rs`), long-lived daemon node (`node.rs`), and one-shot CLI sync/probe (`oneshot.rs`).
- **`tests/`**: In-process relay integration tests covering joining, bidirectional sync, and unauthorized peer rejection.

## Boundaries

- Knows nothing about checkouts or paths beyond what the caller passes in; the `rebyte` binary supplies log access (`LogAccess`), the key seed and the file paths (see [peer_sync](/crates/rebyte/src/systems/peer_sync/README.md)).
- Never decides whether an operation is valid: that is the log's apply rules in `rebyte_storage`.
