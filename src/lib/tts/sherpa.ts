import { base } from '$app/paths';

import type { DownloadProgress } from '$lib/host-progress';

import {
	artifactUrl,
	BROWSER_TTS_MODELS,
	MODEL_CACHE_NAME,
	ttsAssetUrl,
	type TtsModelId,
	WORKER_SCRIPT_FILE
} from './models';
import { encodeWav } from './wav';

// The other side of this protocol is `static/tts/sherpa-worker.js`; keep the two in step by hand.

interface SherpaConfig {
	artifacts: { file: string; url: string; bytes: number }[];
	scripts: string[];
	cacheName: string;
	ttsConfig: Readonly<Record<string, unknown>>;
}

type SherpaRequest =
	| { type: 'init'; config: SherpaConfig }
	| { type: 'generate'; id: number; text: string; speakerId: number; speed: number };

type SherpaResponse =
	| { type: 'progress'; file: string; loaded: number; total: number }
	| { type: 'ready'; sampleRate: number; numSpeakers: number }
	| { type: 'audio'; id: number; samples: Float32Array; sampleRate: number }
	| { type: 'failed'; id?: number; message: string };

function workerConfig(modelId: TtsModelId): SherpaConfig {
	const model = BROWSER_TTS_MODELS[modelId];
	return {
		artifacts: model.artifacts.map((artifact) => ({
			file: artifact.file,
			url: artifactUrl(modelId, artifact.file),
			bytes: artifact.bytes
		})),
		scripts: model.scripts.map((file) => ttsAssetUrl(file, base)),
		cacheName: MODEL_CACHE_NAME,
		ttsConfig: model.ttsConfig
	};
}

interface Pending {
	resolve: (audio: { samples: Float32Array; sampleRate: number }) => void;
	reject: (cause: Error) => void;
}

/** One worker per model: each package is its own Emscripten build. */
interface ModelSession {
	readonly modelId: TtsModelId;
	worker: Worker | null;
	ready: Promise<void> | null;
	readyResolve: (() => void) | null;
	readyReject: ((cause: Error) => void) | null;
	readonly pending: Map<number, Pending>;
	readonly watchers: Set<(progress: DownloadProgress) => void>;
}

const sessions = new Map<TtsModelId, ModelSession>();
let nextRequestId = 1;

function sessionFor(modelId: TtsModelId): ModelSession {
	let session = sessions.get(modelId);
	if (!session) {
		session = {
			modelId,
			worker: null,
			ready: null,
			readyResolve: null,
			readyReject: null,
			pending: new Map(),
			watchers: new Set()
		};
		sessions.set(modelId, session);
	}
	return session;
}

function teardown(session: ModelSession, cause: Error): void {
	for (const request of session.pending.values()) request.reject(cause);
	session.pending.clear();
	session.readyReject?.(cause);
	session.readyResolve = null;
	session.readyReject = null;
	session.ready = null;
	session.worker?.terminate();
	session.worker = null;
}

function handle(session: ModelSession, message: SherpaResponse): void {
	switch (message.type) {
		case 'progress':
			for (const watch of session.watchers) watch(message);
			return;
		case 'ready':
			console.info(
				`[tts] ${BROWSER_TTS_MODELS[session.modelId].label} ready: ${message.numSpeakers} speakers at ${message.sampleRate} Hz.`
			);
			session.readyResolve?.();
			session.readyResolve = null;
			session.readyReject = null;
			return;
		case 'audio': {
			const request = session.pending.get(message.id);
			session.pending.delete(message.id);
			request?.resolve({ samples: message.samples, sampleRate: message.sampleRate });
			return;
		}
		case 'failed': {
			const error = new Error(message.message);
			if (message.id === undefined) {
				// A start-up failure: nothing loaded, so drop the worker entirely
				// and let a later attempt rebuild it (the files are cached by then).
				teardown(session, error);
				return;
			}
			const request = session.pending.get(message.id);
			session.pending.delete(message.id);
			request?.reject(error);
			return;
		}
	}
}

/** Loads a model, downloading it first if this browser has not kept it. */
export async function initSherpa(
	modelId: TtsModelId,
	onProgress?: (progress: DownloadProgress) => void
): Promise<void> {
	const session = sessionFor(modelId);
	if (onProgress) session.watchers.add(onProgress);
	try {
		await start(session);
	} finally {
		if (onProgress) session.watchers.delete(onProgress);
	}
}

function start(session: ModelSession): Promise<void> {
	if (session.ready) return session.ready;

	if (typeof Worker === 'undefined') {
		return Promise.reject(new Error('This browser cannot run Web Workers.'));
	}

	session.ready = new Promise<void>((resolve, reject) => {
		session.readyResolve = resolve;
		session.readyReject = reject;

		try {
			session.worker = new Worker(ttsAssetUrl(WORKER_SCRIPT_FILE, base));
		} catch (cause) {
			reject(cause instanceof Error ? cause : new Error(String(cause)));
			session.ready = null;
			return;
		}

		session.worker.onmessage = (event: MessageEvent) =>
			handle(session, event.data as SherpaResponse);
		session.worker.onerror = (event) =>
			teardown(session, new Error(event.message || 'the speech worker crashed'));
		post(session, { type: 'init', config: workerConfig(session.modelId) });
	});

	// Do not remember a failure forever: a dropped connection should not
	// permanently disable speech.
	session.ready.catch(() => {
		session.ready = null;
	});

	return session.ready;
}

function post(session: ModelSession, request: SherpaRequest): void {
	session.worker?.postMessage(request);
}

export async function synthesize(
	modelId: TtsModelId,
	text: string,
	speakerId: number,
	speed: number
): Promise<Blob> {
	const session = sessionFor(modelId);
	await start(session);

	const id = nextRequestId++;
	const audio = await new Promise<{ samples: Float32Array; sampleRate: number }>(
		(resolve, reject) => {
			session.pending.set(id, { resolve, reject });
			post(session, { type: 'generate', id, text, speakerId, speed });
		}
	);

	return new Blob([encodeWav(audio.samples, audio.sampleRate)], { type: 'audio/wav' });
}
