/** The app's own core over the same SQLite build, in memory and in-process: not a mock. */
import { readFileSync } from 'node:fs';

import sqlite3InitModule from '@sqlite.org/sqlite-wasm';

import { getDeviceId } from '$lib/device';
import type { KnowledgeItem } from '$lib/types';

import { ready } from './backend';
import type { EventType, Fact, PayloadFor } from './events.testing';
import { directOf, openCore, queryRows, type SqlParam } from './host';
import { promised, type Backend, type Direct } from './protocol';
import { initSync } from './wasm/sapling_core';

/** The backend, plus the core's seeding and inspection hooks made async to match. */
export interface TestBackend extends Backend {
	commit<T extends EventType>(type: T, payload: PayloadFor<T>): Promise<void>;
	commitAll(facts: Fact[]): Promise<void>;
	query<T>(sql: string, params?: SqlParam[]): Promise<T[]>;
	direct: Direct<Backend>;
}

let loaded = false;

/**
 * Instantiates the wasm core from the file `pnpm core:wasm` wrote, once per
 * module — the browser fetches the same bytes by URL.
 */
export function loadWasmCore(): void {
	if (loaded) return;
	const bytes = readFileSync(new URL('./wasm/sapling_core_bg.wasm', import.meta.url));
	initSync({ module: bytes as BufferSource });
	loaded = true;
}

/** Items filed whole, stored memory included, which no app code does. */
export async function upsertItems(items: KnowledgeItem[]): Promise<void> {
	await (await ready()).upsertItems(items);
}

/** A fresh in-memory backend. `clock` pins what the core reads as now. */
export async function makeTestBackend(
	deviceId: string = getDeviceId(),
	clock?: () => number
): Promise<TestBackend> {
	loadWasmCore();
	const sqlite3 = await sqlite3InitModule();
	const db = new sqlite3.oo1.DB(':memory:');
	const core = openCore(db, { deviceId, clock });
	const direct = directOf(core);
	return {
		...promised(direct),
		direct,
		commit: async (type, payload) => core.commitAll(JSON.stringify([{ type, payload }])),
		commitAll: async (facts) => core.commitAll(JSON.stringify(facts)),
		query: async <T>(sql: string, params: SqlParam[] = []) => queryRows<T>(db, sql, params)
	};
}
