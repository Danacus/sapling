/**
 * Each `fixtures/` directory is an event log in and every read out, run here through the wasm
 * build and natively by `tests/golden.rs`. Rebless with `pnpm golden:update`.
 */
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { makeTestBackend, type TestBackend } from './backend.testing';
import type { ContentObject } from './generated/index';

const FIXTURES = join(dirname(fileURLToPath(import.meta.url)), 'fixtures');
const UPDATE = process.env.UPDATE_GOLDEN === '1';

const PENDING_LIMIT = 100;

/**
 * `activity` buckets by local calendar day, so the reads are only
 * reproducible under one time zone. Pinned for this file and put back afterwards.
 */
const originalTz = process.env.TZ;
beforeAll(() => {
	process.env.TZ = 'UTC';
});
afterAll(() => {
	if (originalTz === undefined) delete process.env.TZ;
	else process.env.TZ = originalTz;
});

interface RawEvent {
	seq: number;
	id: string;
	type: string;
	at: number;
	device: string;
	payload: unknown;
}

interface Fixture {
	name: string;
	dir: string;
	meta: {
		deviceId: string;
		now: number;
		orderFree: boolean;
		note?: string;
	};
	events: RawEvent[];
	objects: ContentObject[];
}

function loadFixtures(): Fixture[] {
	return readdirSync(FIXTURES, { withFileTypes: true })
		.filter((entry) => entry.isDirectory())
		.map((entry) => {
			const dir = join(FIXTURES, entry.name);
			const file = JSON.parse(readFileSync(join(dir, 'events.json'), 'utf8')) as Omit<
				Fixture,
				'name' | 'dir' | 'objects'
			>;
			const objectsPath = join(dir, 'objects.json');
			const objects = existsSync(objectsPath)
				? Object.entries(
						JSON.parse(readFileSync(objectsPath, 'utf8')) as Record<string, string>
					).map(([hash, bytes]) => ({ hash, bytes }))
				: [];
			return { name: entry.name, dir, ...file, objects };
		})
		.sort((a, b) => compare(a.name, b.name));
}

/** Code-unit order: the same on every platform and in every language, unlike a locale sort. */
function compare(a: string, b: string): number {
	return a < b ? -1 : a > b ? 1 : 0;
}

function byId<T extends { id: string }>(rows: T[]): T[] {
	return [...rows].sort((a, b) => compare(a.id, b.id));
}

function unique(values: (string | undefined)[]): string[] {
	return [...new Set(values.filter((v): v is string => typeof v === 'string'))].sort(compare);
}

function field(payload: unknown, key: string): string | undefined {
	const value = (payload as Record<string, unknown> | null)?.[key];
	return typeof value === 'string' ? value : undefined;
}

/** Every id the log mentions, per kind — what the parameterised reads are probed with. */
function idsIn(events: RawEvent[]) {
	const of = (types: string[], key: string) =>
		events.filter((e) => types.includes(e.type)).map((e) => field(e.payload, key));
	return {
		items: unique([
			...of(['itemAdded'], 'id'),
			...of(['itemReviewed', 'reviewAmended', 'itemUpdated', 'itemDeleted'], 'itemId')
		]),
		terms: unique(of(['itemAdded'], 'term')),
		texts: unique([
			...of(['textAdded'], 'id'),
			...of(['textDeleted', 'textRevised', 'textMediaSet', 'wordLookedUp', 'studied'], 'textId')
		]),
		conversations: unique([
			...of(['conversationStarted'], 'id'),
			...of(['turnAdded', 'conversationDeleted'], 'conversationId')
		])
	};
}

function canonical<T>(value: T): T {
	return JSON.parse(JSON.stringify(value === undefined ? null : value)) as T;
}

async function byKey<T>(ids: string[], read: (id: string) => Promise<T>) {
	const entries = await Promise.all(ids.map(async (id) => [id, (await read(id)) ?? null] as const));
	return Object.fromEntries(entries);
}

/** Every row of a table no method reads out whole; `content` and `fsrsCard` are JSON. */
async function table(backend: TestBackend, from: string): Promise<Record<string, unknown>[]> {
	const rows = await backend.query<Record<string, unknown>>(`SELECT * FROM ${from}`);
	const JSON_COLUMNS = new Set(['content', 'fsrsCard']);
	const cell = (name: string, value: unknown) =>
		typeof value === 'string' && JSON_COLUMNS.has(name) ? JSON.parse(value) : value;
	return rows.map((row) =>
		Object.fromEntries(Object.entries(row).map(([name, value]) => [name, cell(name, value)]))
	);
}

/** Every read, in a fixed shape; what the protocol leaves unordered is sorted. */
async function probe(backend: TestBackend, events: RawEvent[]): Promise<Record<string, unknown>> {
	const ids = idsIn(events);
	return canonical({
		getProfile: await backend.getProfile(),
		getAllItems: byId(await backend.getAllItems()),
		getItem: await byKey(ids.items, (id) => backend.getItem(id)),
		tables: {
			challenges: await table(backend, 'challenges ORDER BY id'),
			results: await table(backend, 'results ORDER BY id'),
			ratings: await table(backend, 'difficultyParts ORDER BY key'),
			writeCards: await table(backend, "cards WHERE template = 'write' ORDER BY id")
		},
		home: await backend.home(true),
		activity: await backend.activity(),
		studySessions: await backend.studySessions(0),
		getTexts: await backend.getTexts(),
		getText: await byKey(ids.texts, (id) => backend.getText(id)),
		missingObjects: await backend.missingObjects(),
		writingSession: await backend.writingSession(),
		getReviewSettings: await backend.getReviewSettings(),
		reviewQueue: await backend.reviewQueue(),
		reviewDecks: await backend.reviewDecks(),
		clipsFor: await byKey(ids.terms, (term) => backend.clipsFor([term])),
		getKnownTerms: [...(await backend.getKnownTerms())].sort(compare),
		getConversations: await backend.getConversations(),
		getConversation: await byKey(ids.conversations, (id) => backend.getConversation(id)),
		exportData: JSON.parse(await backend.exportData()) as unknown,
		pendingEvents: await backend.pendingEvents(PENDING_LIMIT),
		getPullCursor: await backend.getPullCursor()
	});
}

/** The reads that are data. Sync bookkeeping differs, by design, on a backend that imported the log. */
function dataOnly(reads: Record<string, unknown>): Record<string, unknown> {
	const { pendingEvents: _pending, getPullCursor: _cursor, ...data } = reads;
	return data;
}

/** The keys the FSRS model computes, compared within a tolerance. */
const MODEL_FLOATS = new Set(['stability', 'difficulty', 'retrievability', 'strength']);
const LEARNED_PARTS = 'ratings';
const MODEL_TOLERANCE = 1e-4;

/** `actual` with every model float close enough to `expected`'s replaced by it. */
function nearModel(actual: unknown, expected: unknown, key = '', learned = false): unknown {
	if (typeof actual === 'number' && typeof expected === 'number') {
		const close =
			(learned || MODEL_FLOATS.has(key)) &&
			Math.abs(actual - expected) <=
				MODEL_TOLERANCE * Math.max(Math.abs(actual), Math.abs(expected));
		return close ? expected : actual;
	}
	if (Array.isArray(actual) && Array.isArray(expected)) {
		return actual.map((value, i) => nearModel(value, expected[i], '', learned));
	}
	if (actual && expected && typeof actual === 'object' && typeof expected === 'object') {
		const other = expected as Record<string, unknown>;
		return Object.fromEntries(
			Object.entries(actual).map(([k, value]) => [
				k,
				nearModel(value, other[k], k, learned || k === LEARNED_PARTS)
			])
		);
	}
	return actual;
}

async function fresh(fixture: Fixture): Promise<TestBackend> {
	return makeTestBackend(fixture.meta.deviceId, () => fixture.meta.now);
}

/**
 * The fixture's objects, stored the way a sync fetch stores them — after the
 * log, so a text that names one becomes readable with no rebuild.
 */
async function holdObjects(backend: TestBackend, fixture: Fixture): Promise<void> {
	const accepted = await backend.putObjects(fixture.objects);
	expect(accepted, `${fixture.name}: an object in objects.json does not verify`).toBe(
		fixture.objects.length
	);
}

async function applied(fixture: Fixture, events: RawEvent[] = fixture.events) {
	const backend = await fresh(fixture);
	const count = await backend.applyRemote(events);
	await holdObjects(backend, fixture);
	return { backend, count };
}

function expectedOf(fixture: Fixture): Record<string, unknown> | undefined {
	const path = join(fixture.dir, 'expected.json');
	return existsSync(path)
		? (JSON.parse(readFileSync(path, 'utf8')) as Record<string, unknown>)
		: undefined;
}

describe('golden fixtures', () => {
	const fixtures = loadFixtures();

	it('has fixtures to run', () => {
		expect(fixtures.length).toBeGreaterThan(0);
	});

	for (const fixture of fixtures) {
		describe(fixture.name, () => {
			it('logs every row — a row the gate rejects is a fixture bug, not a case', async () => {
				const { count } = await applied(fixture);
				expect(count).toBe(fixture.events.length);
			});

			it(UPDATE ? 'writes expected.json' : 'reads match expected.json', async () => {
				const { backend } = await applied(fixture);
				const reads = await probe(backend, fixture.events);
				if (UPDATE) {
					writeFileSync(
						join(fixture.dir, 'expected.json'),
						JSON.stringify(reads, null, '\t') + '\n'
					);
					return;
				}
				const expected = expectedOf(fixture);
				expect(
					expected,
					`${fixture.name}/expected.json is missing — run pnpm golden:update`
				).toBeDefined();
				expect(nearModel(reads, expected)).toEqual(expected);
			});

			it('reads the same after applying the log twice', async () => {
				const { backend } = await applied(fixture);
				const once = await probe(backend, fixture.events);
				await backend.applyRemote(fixture.events);
				expect(await probe(backend, fixture.events)).toEqual(once);
			});

			it('reads the same from a fresh backend that imported the export', async () => {
				const { backend } = await applied(fixture);
				const restored = await fresh(fixture);
				await restored.importData(await backend.exportData());
				// A v4 export carries the objects its events reference, so the
				// restored backend reads every text with nothing re-stored by hand.
				expect(dataOnly(await probe(restored, fixture.events))).toEqual(
					dataOnly(await probe(backend, fixture.events))
				);
			});

			it('exports the log it was given, field for field', async () => {
				const { backend } = await applied(fixture);
				const exported = JSON.parse(await backend.exportData()) as { events: unknown[] };
				const seen = new Set<string>();
				const input = fixture.events
					.filter((event) => !seen.has(event.id) && seen.add(event.id))
					.sort((a, b) => a.seq - b.seq)
					.map(({ seq: _seq, ...event }) => event);
				expect(exported.events).toEqual(input);
			});

			(fixture.meta.orderFree ? it : it.skip)(
				'reads the same in reverse arrival order',
				async () => {
					const forwards = await applied(fixture);
					const backwards = await applied(fixture, [...fixture.events].reverse());
					expect(await probe(backwards.backend, fixture.events)).toEqual(
						await probe(forwards.backend, fixture.events)
					);
				}
			);
		});
	}
});
