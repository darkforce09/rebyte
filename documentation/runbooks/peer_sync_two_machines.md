# Peer Sync: Two-Machine Setup and Test

**Status:** live

How Sam (owner, Linux) and David (member, Windows) share the project data held in `state.db` peer to peer, with the relay running on Sam's own computer, and how both confirm they hold the same state. How the sync works is in [rebyte_peer](/crates/rebyte_peer/README.md).

Terms:
- **Relay:** `rebyte relay`, the iroh relay server inside the `rebyte` binary. Peers that cannot reach each other directly send their (end-to-end encrypted) traffic through it. It holds no project data.
- **Daemon:** `rebyte daemon`. While it runs, it stays connected to the other members and pushes every new operation within a second. Without it, a command that writes data syncs once on exit (5 seconds per peer; an offline peer is reported and skipped).
- **Ticket:** text printed by `rebyte peer invite`. It names the inviter, the invitee's key and the relay URL. It carries no secret; only the invitee's key can use it.

Sam's database already holds the member list with Sam's key as owner, so `rebyte peer init` is not needed (it refuses when a member list exists). All commands below need a `rebyte` built from a `main` that includes the peer phase.

## 1. Sam's machine: run the relay

There is no server. The relay runs on one member's own computer, here Sam's; any member's computer can do it. Peers only need it while that computer is on.

1. Start the relay in its own terminal:

   ```bash
   rebyte relay --bind 0.0.0.0:3340
   ```

   It prints `relay listening on 0.0.0.0:3340`. To start it with the session, make it a systemd user service (`ExecStart=<repo>/target/release/rebyte relay --bind 0.0.0.0:3340`, `Restart=always`).
2. On Sam's router, forward **TCP 3340** to Sam's computer, and open TCP 3340 in its firewall. No UDP port needs forwarding: direct peer-to-peer paths are hole-punched, and the relay carries the traffic when that fails.
3. Note the public URL, `http://<public IP or DNS name>:3340`. From outside (for example David's machine), `curl -sI http://<public>:3340/` must answer (any HTTP status).

## 2. Sam's daemon

```bash
rebyte peer set relay-url http://127.0.0.1:3340
rebyte daemon stop
rebyte daemon
```

Keep `rebyte daemon` running in its own terminal (an auto-started daemon also syncs, but exits when idle). Check:

```bash
rebyte peer status
```

It shows `daemon: running`, the relay URL, and the data state id with the operation count.

## 3. David's machine (Windows, fresh clone)

```powershell
git clone <repo URL> a3-cpp
cd a3-cpp
cargo build --locked --release -p rebyte
.\target\release\rebyte.exe peer id
```

`peer id` creates `.rebyte\config\peer.key` and prints its public key (64 hex digits). David sends that id to Sam. `rebyte setup` comes after joining (step 5): its checks read the project configuration, which arrives with the log.

## 4. Sam invites David

```bash
rebyte peer invite <David's id> --name David --relay http://<public IP or DNS name>:3340
```

This records `peer.add` (David becomes a member) and prints the ticket on stdout (one line starting `rebyte-ticket-`). Sam sends the ticket to David. Sam's daemon must be running while David joins.

## 5. David joins

```powershell
.\target\release\rebyte.exe peer join <ticket>
.\target\release\rebyte.exe setup --accept-msvc-license
.\target\release\rebyte.exe daemon
```

`peer join` saves the relay URL and Sam's id in `.rebyte\config\peer.json`, then pulls the whole log once (about 81,500 operations; 8 seconds on the local test). It prints `received N operations; this machine is David (member)`. If Windows Defender asks, allow `rebyte.exe` on private networks. Keep `rebyte daemon` running in its own terminal.

## 6. Confirm identical state

On both machines:

```bash
rebyte peer status
rebyte status > status.txt
rebyte claim list
rebyte waive list
```

- `peer status`: the same `data state` id and operation count on both, the other member listed as `connected, 0 ahead, 0 behind`, and the same `rejected operations` list.
- `status.txt`: byte-identical (compare with `fc` on Windows or `diff`).
- `claim list` and `waive list`: identical except the first line, `Machine owner: …`.

## 7. Gate: claims and waivers both ways, then an offline conflict

With both daemons running:

1. David claims a free band, e.g. `rebyte claim add <area> --min-bytes 180 --max-bytes 250`. Within a few seconds Sam's `rebyte claim list` shows it.
2. Sam claims a band on another area. David sees it.
3. Waiver one way and back: on David's machine `rebyte waive revoke SuppressCache 0x1413ac8e0` (the one existing waiver; the function drops to `review`). Sam's `rebyte waive list` shows `no signed waivers`. Sam then re-signs it:

   ```bash
   rebyte waive sign SuppressCache 0x1413ac8e0 --instructions 0x1413aca67,0x1413aca6b --reason "Inlined Falloff(sqrtf(squared), reach) distance >= radius branch is mathematically unreachable behind squared < reach*reach within non-hanging loop bounds"
   ```

   David's `rebyte waive list` shows it again.
4. Offline conflict: take David's machine off the network (Wi-Fi off or cable out). Both claim overlapping bands of the same area, e.g. David `rebyte claim add world --min-bytes 250 --max-bytes 300`, Sam `rebyte claim add world --min-bytes 260 --max-bytes 320`. Each machine accepts its own claim locally.
5. Put David's machine back on the network. Within about 30 seconds the daemons reconnect. On both machines `rebyte peer status` shows the same data state id and the same single rejection, e.g. `Sam seq N claim.add: overlaps David's claim on world 250-300` (the claim with the earlier clock wins). `rebyte claim list` is identical on both.

## 8. Without a network: the log in files

When the two machines cannot reach each other, the log travels as JSON files. A file holds the same signed operations the network sync sends, so an import checks every signature and applies the same rules, and a hand-edited operation fails the import.

A tracked `*.json` breaks the `no-tracked-data-files` law, so export files never go on `main`: commit them on the branch `data-transfer`, which holds nothing else and is never merged.

**First join** (David's machine has no log yet):

1. David runs `rebyte peer join <ticket>`. It reports that it could not reach the inviter, but it saves Sam's key from the ticket. A machine without a member list imports only a project that this key started.
2. Sam runs `rebyte data export sam.json` and pushes the file. The command warns when the file passes 50 MB (GitHub refuses 100 MB); `--max-ops N` splits the export into `sam.1.json`, `sam.2.json`, and so on.
3. David runs `rebyte data import sam.json` (all parts of a split export in one command), then `rebyte setup --accept-msvc-license`. The import prints the number of new operations, `this machine is David (member)` and the data state id.

**Afterwards, in either direction:**

1. The sender exports what the other machine lacks: `rebyte data export david.json --have sam.json`, where `sam.json` is the last file received from the other machine (its `holds` field says what that machine held). Anything the other machine has received since is sent again and skipped by its import.
2. The receiver runs `rebyte data import david.json`.
3. Both compare `rebyte data id`.

An import stores a whole file or nothing. Importing a file twice changes nothing. A file that continues after operations the importer lacks is refused with the operation number it needs.

## Troubleshooting

- `peer status` lists the other member as `not connected`: check that the other daemon runs, that both `peer.json` files name a relay URL that reaches Sam's relay, and the daemon's output for lines starting `peer:` after the program name (its terminal, or `.rebyte/logs/daemon.log` for an auto-started daemon).
- `refused …: not a member` in a daemon log: that key was never added or was removed; the owner runs `rebyte peer invite` again.
- A command reports `<peer> offline (…); sync later`: nothing is lost; the next sync (daemon or `rebyte peer sync`) sends it.
- `peer.json` settings change only take effect after `rebyte daemon stop` and a restart.
