/**
 * What the Rust core borrows from JavaScript: a database, a clock, ids and a calendar. JSON
 * strings cross both ways; an `undefined` answer is no string at all.
 */
import type { Database } from '@sqlite.org/sqlite-wasm';

import { newUuid } from '$lib/device';
import { localDay, localHour } from './day';
import { BACKEND_METHODS, type Backend, type BackendMethod, type Direct } from './protocol';
import { WasmCore } from './wasm/sapling_core';

export type SqlParam = string | number | null;

interface HostOptions {
	/** A `localStorage` fact the Worker cannot read; the window sends it. */
	deviceId: string;
	clock?: () => number;
	ids?: () => string;
}

export function queryRows<T>(db: Database, sql: string, params: SqlParam[] = []): T[] {
	return db.exec(sql, { bind: params, rowMode: 'object', returnValue: 'resultRows' }) as T[];
}

/**
 * Opens the core, which rebuilds an older database's read tables from the log before the first
 * call.
 */
export function openCore(db: Database, options: HostOptions): WasmCore {
	const exec = (sql: string, params: string): void => {
		db.exec(sql, { bind: JSON.parse(params) as SqlParam[] });
	};
	const query = (sql: string, params: string): string =>
		JSON.stringify(queryRows(db, sql, JSON.parse(params) as SqlParam[]));
	return new WasmCore(
		options.deviceId,
		exec,
		query,
		localDay,
		localHour,
		options.clock ?? Date.now,
		options.ids ?? newUuid
	);
}

/** The core's `dispatch`, as the synchronous `Backend` both the Worker and the test rig wrap. */
export function directOf(core: WasmCore): Direct<Backend> {
	const direct: Partial<Record<BackendMethod, unknown>> = {};
	for (const method of BACKEND_METHODS) {
		direct[method] = (...args: unknown[]): unknown => {
			const answer = core.dispatch(method, JSON.stringify(args));
			return answer === undefined ? undefined : (JSON.parse(answer) as unknown);
		};
	}
	return direct as Direct<Backend>;
}
