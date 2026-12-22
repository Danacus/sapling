/** Request parsing, pure and apart from `index.ts`, which may export only handlers. */
import { isValidPhrase, normalizePhrase } from './phrase';

export const MAX_PULL = 1000;

export const MAX_MISSING = 500;

/** The largest object a room stores: Durable Object SQLite rows cap at 2 MB. */
export const MAX_OBJECT_BYTES = 1024 * 1024;

/** The most object hashes one event may declare for its owner. */
export const MAX_EVENT_OBJECTS = 16;

/** Keeps the edge tables from being used as free storage. */
export const MAX_OWNER_LENGTH = 512;

/**
 * One event. `owner`, `objects` and `retire` name the content objects it adds or ends
 * (`docs/sync.md`); they are never returned by a pull.
 */
interface WireEvent {
	id: string;
	type: string;
	at: number;
	device: string;
	payload: unknown;
	owner?: string;
	objects?: string[];
	retire?: string;
}

const HASH = /^sha256:[0-9a-f]{64}$/;

/** One spelling per hash, so a room never holds the same bytes twice. */
export function isObjectHash(value: unknown): value is string {
	return typeof value === 'string' && HASH.test(value);
}

export async function objectHash(bytes: ArrayBuffer | Uint8Array): Promise<string> {
	const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
	return `sha256:${Array.from(digest, (byte) => byte.toString(16).padStart(2, '0')).join('')}`;
}

/**
 * The object a `/objects/<H>` path names. `{ hash: undefined }` is a malformed name, which is a
 * 400, not a 404.
 */
export function objectPath(pathname: string): { hash: string | undefined } | undefined {
	const match = /^\/objects\/([^/]+)$/.exec(pathname);
	if (!match || match[1] === 'missing') return undefined;
	return { hash: isObjectHash(match[1]) ? match[1] : undefined };
}

export function missingQuery(body: unknown): string[] | undefined {
	if (typeof body !== 'object' || body === null) return undefined;
	const hashes = (body as { hashes?: unknown }).hashes;
	if (!Array.isArray(hashes) || hashes.length > MAX_MISSING) return undefined;
	return hashes.every(isObjectHash) ? hashes : undefined;
}

/** The normalised phrase in an `Authorization` header, or `undefined`. */
export function bearerPhrase(header: string | null): string | undefined {
	const match = /^bearer\s+(.+)$/i.exec(header?.trim() ?? '');
	if (!match) return undefined;
	const phrase = normalizePhrase(match[1]);
	return isValidPhrase(phrase) ? phrase : undefined;
}

/** `after`/`limit` off a pull URL, clamped. `limit=0` is a liveness probe. */
export function pullRange(url: URL): { after: number; limit: number } {
	const after = integer(url.searchParams.get('after'), 0);
	const limit = integer(url.searchParams.get('limit'), MAX_PULL);
	return { after: Math.max(after, 0), limit: Math.min(Math.max(limit, 0), MAX_PULL) };
}

function integer(raw: string | null, fallback: number): number {
	if (raw === null) return fallback;
	const parsed = Number.parseInt(raw, 10);
	return Number.isFinite(parsed) ? parsed : fallback;
}

export function pushedEvents(body: unknown): WireEvent[] | undefined {
	if (typeof body !== 'object' || body === null) return undefined;
	const events = (body as { events?: unknown }).events;
	if (!Array.isArray(events)) return undefined;
	const parsed: WireEvent[] = [];
	for (const raw of events) {
		if (typeof raw !== 'object' || raw === null) return undefined;
		const { id, type, at, device } = raw as Record<string, unknown>;
		if (typeof id !== 'string' || id === '') return undefined;
		if (typeof type !== 'string' || typeof at !== 'number' || typeof device !== 'string') {
			return undefined;
		}
		const refs = objectRefs(raw as Record<string, unknown>);
		if (refs === undefined) return undefined;
		parsed.push({ id, type, at, device, payload: (raw as { payload?: unknown }).payload, ...refs });
	}
	return parsed;
}

/** One envelope's object fields, or `undefined` if any is malformed. `null` reads as absent. */
function objectRefs(
	raw: Record<string, unknown>
): Pick<WireEvent, 'owner' | 'objects' | 'retire'> | undefined {
	const refs: Pick<WireEvent, 'owner' | 'objects' | 'retire'> = {};
	const { owner, objects, retire } = raw;
	if (owner != null) {
		if (!isOwner(owner)) return undefined;
		refs.owner = owner;
	}
	if (objects != null) {
		if (refs.owner === undefined || !Array.isArray(objects)) return undefined;
		if (objects.length > MAX_EVENT_OBJECTS || !objects.every(isObjectHash)) return undefined;
		refs.objects = objects;
	}
	if (retire != null) {
		if (!isOwner(retire)) return undefined;
		refs.retire = retire;
	}
	return refs;
}

function isOwner(value: unknown): value is string {
	return typeof value === 'string' && value !== '' && value.length <= MAX_OWNER_LENGTH;
}
