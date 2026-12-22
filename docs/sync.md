# The log and sync

## Events

`{ id, type, at, device, payload }`. An id is applied once. `at` is when it happened, and decides last-writer-wins. Rows are stored, pushed and exported verbatim, including ones this build cannot read, so an older device passes on a newer one's events intact.

Events of an added language are wrapped in `profileEvent { profileId, type, payload }`. The log holds every language; the read tables hold the active one, and switching rebuilds them.

A deletion is a tombstone, and nothing revives it. Card events are in [cards.md](cards.md).

## Content objects

A text's body is not in the log. It is an immutable object named `sha256:<hex>` after its exact bytes, at most 1 MiB, and the event carries only the name.

- `textAdded` has exactly one of `segments` (old events) or `content` (a hash). `textRevised` points at another object. `textMediaSet` replaces the recordings: at most one YouTube link and one file.
- Every ingress checks the hash and refuses a mismatch.
- A missing object is a state, not an error: the text stays hidden until it arrives.
- `object_refs` in `sapling-domain` derives an event's `owner`, `objects` and `retire` when it is pushed. They are never stored locally.
- Objects survive a rebuild and only a reset clears them. **Nothing is garbage-collected.** If that is ever built: delete only an object that has owners, all of them retired.

## A cycle

1. Name the room. If it changed since last time, clear every push stamp and the pull cursor. The next cycle then sends and reads everything, and the libraries merge.
2. Push pending events in pages of 500, uploading each page's missing objects first.
3. Pull pages of 1000. The cursor moves only after a page is applied.
4. Fetch the objects texts still lack.

An interruption costs a repeated request, never an event. Every failure is an outcome with a message.

## The relay

`worker/` is a Cloudflare Worker with one Durable Object per room. It orders and stores, and never merges or reads a payload.

| Request | Answer |
|---|---|
| `POST /push` `{ events }` | `{ seqs }`; a known id returns its old `seq` |
| `GET /pull?after=&limit=` | `{ events, latest }`; limit at most 1000 |
| `POST /objects/missing` `{ hashes }` | `{ missing }`; at most 500 |
| `PUT` or `GET /objects/<hash>` | `204`, or the bytes |
| `GET /` | health text |

The pairing phrase is 20 characters of Crockford base32, sent as `Authorization: Bearer`. The Worker normalises and hashes it to find the room, and never stores it. Its rules and the client's are tested against the same `crates/sapling-sync/fixtures/phrases.json`.

## Runbook

- Run it locally with `pnpm sync:dev` (port 8787); deploy with `pnpm sync:deploy`.
- Limit who it serves: `wrangler secret put SYNC_ALLOWED_PHRASES`, comma-separated.
- Point a build at it with `VITE_SYNC_URL`. Unset means no sync.
- Deploy the Worker before a client that needs something new from it.
