/**
 * The boundary between the app and its backend. `Backend` is generated from the method table in
 * `crates/sapling-protocol`; only the transport's own types are written here.
 */
import { BACKEND_METHODS, type Backend } from './generated/backend';

export { BACKEND_METHODS, EXPORT_VERSION, type Backend } from './generated/backend';
export type { ConversationSummary, ExportEnvelope, LanguageProfile } from './generated/index';

export type BackendMethod = (typeof BACKEND_METHODS)[number];

export function isBackendMethod(name: string): name is BackendMethod {
	return (BACKEND_METHODS as readonly string[]).includes(name);
}

/**
 * The same interface answering synchronously — what runs beside SQLite, where
 * every statement is blocking anyway and a method is one transaction.
 */
export type Direct<B> = {
	[M in keyof B]: B[M] extends (...args: infer A) => Promise<infer R> ? (...args: A) => R : never;
};

export function promised(direct: Direct<Backend>): Backend {
	const backend: Partial<Record<BackendMethod, unknown>> = {};
	for (const method of BACKEND_METHODS) {
		const fn = direct[method] as (...args: unknown[]) => unknown;
		backend[method] = async (...args: unknown[]) => fn(...args);
	}
	return backend as Backend;
}

type BackendRequest = {
	[M in BackendMethod]: { id: number; method: M; args: Parameters<Backend[M]> };
}[BackendMethod];

/**
 * Answers one request. The request's `method` and `args` agree by construction;
 * the cast is because the type system cannot correlate them across the union.
 */
export function dispatch(direct: Direct<Backend>, request: BackendRequest): unknown {
	const fn = direct[request.method] as (...args: unknown[]) => unknown;
	return fn(...request.args);
}

export type WorkerInbound = { init: { deviceId: string } } | BackendRequest;

export type WorkerOutbound =
	| { ready: true }
	| { bootError: string }
	| { id: number; result: unknown }
	| { id: number; error: string };
