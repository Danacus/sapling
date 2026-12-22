/**
 * Lends the Rust model calls (`crates/sapling-llm`) their transport, store and endpoint. The
 * key goes nowhere else.
 */

import { callStore } from '$lib/db/backend';
import { DEFAULT_MODEL, getApiKey, getBaseUrl, getModel } from '$lib/db/settings';
import type {
	Endpoint,
	ErrorKind,
	ProgressStep,
	LlmError as WireError,
	TokenUsage
} from '$lib/db/generated/index';
import type { Llm } from '$lib/db/generated/llm';
import { llm } from '$lib/db/wasm/sapling_core';
import { loadWindowCore } from '$lib/db/window-core';
import { isMockMode } from './mock';
import { recordUsage } from './usage';

export type LlmErrorKind = ErrorKind;

/**
 * Every failure out of `$lib/llm`, rebuilt from the core's error JSON so a
 * caller can `instanceof` it. Rust writes `message` for a human.
 */
export class LlmError extends Error {
	readonly kind: LlmErrorKind;
	/** HTTP status, when the failure came from a response. */
	readonly status?: number;

	constructor(kind: LlmErrorKind, message: string, options?: { status?: number }) {
		super(message);
		this.name = 'LlmError';
		this.kind = kind;
		this.status = options?.status;
	}
}

export interface CallOptions {
	signal?: AbortSignal;
	/** For the calls that report progress. */
	onProgress?: (step: ProgressStep) => void;
}

function endpoint(): string | undefined {
	if (isMockMode()) return undefined;
	const live: Endpoint = {
		apiKey: getApiKey() ?? '',
		model: getModel() || DEFAULT_MODEL,
		baseUrl: getBaseUrl()
	};
	return JSON.stringify(live);
}

/** What the core knows an aborted request by, so it can give up instead of retrying. */
const CANCELLED = 'cancelled';

function poster(signal?: AbortSignal) {
	return async (url: string, headers: string, body: string): Promise<string> => {
		if (signal?.aborted) throw new Error(CANCELLED);
		try {
			const response = await fetch(url, {
				method: 'POST',
				headers: JSON.parse(headers) as Record<string, string>,
				body,
				signal
			});
			return JSON.stringify({ status: response.status, body: await response.text() });
		} catch (error) {
			throw signal?.aborted ? new Error(CANCELLED) : error;
		}
	};
}

/** A rejection from the core: an `LlmError` as JSON, or plain text for a malformed call. */
function failure(error: unknown): Error {
	const text = String(error);
	try {
		const wire = JSON.parse(text) as WireError;
		if (typeof wire?.kind === 'string') {
			return new LlmError(wire.kind, wire.message, { status: wire.status });
		}
	} catch {
		/* plain text */
	}
	return new Error(text);
}

/** One model call by name. An aborted call rejects with the signal's reason. */
export async function callLlm<M extends keyof Llm>(
	method: M,
	args: Parameters<Llm[M]>[0],
	opts: CallOptions = {}
): Promise<Awaited<ReturnType<Llm[M]>>> {
	await loadWindowCore();
	let answer: string;
	try {
		const progress = opts.onProgress;
		answer = await llm(
			method,
			JSON.stringify([args]),
			endpoint(),
			poster(opts.signal),
			callStore,
			progress && ((step: string) => progress(JSON.parse(step) as ProgressStep))
		);
	} catch (error) {
		opts.signal?.throwIfAborted();
		throw failure(error);
	}
	const { result, usage } = JSON.parse(answer) as {
		result: Awaited<ReturnType<Llm[M]>>;
		usage?: TokenUsage;
	};
	if (usage) recordUsage(usage);
	return result;
}
