import { inTauri } from '$lib/platform';

import type { ModelSet } from './models';
import type { OcrLine, Raster } from './pipeline';
import type { OcrProgress, OcrRequest, OcrResponse } from './protocol';

export { modelSet, scriptFor } from './models';
export type { OcrLine, Raster } from './pipeline';
export type { OcrProgress } from './protocol';

export interface OcrResult {
	lines: OcrLine[];
}

interface Waiting {
	resolve: (result: OcrResult) => void;
	reject: (error: Error) => void;
	onProgress?: (progress: OcrProgress) => void;
}

let worker: Worker | undefined;
let nextId = 1;
const pending = new Map<number, Waiting>();

function workerOf(): Worker {
	if (worker) return worker;
	worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
	worker.onmessage = ({ data: message }: MessageEvent<OcrResponse>) => {
		const waiting = pending.get(message.id);
		if (!waiting) return;
		if (message.kind === 'progress') return waiting.onProgress?.(message);
		pending.delete(message.id);
		if (message.kind === 'done') waiting.resolve(message);
		else waiting.reject(new Error(message.message));
	};
	return worker;
}

/** Reads a page: in a worker here, on the host in Tauri. The first one downloads the models. */
export async function ocrPage(
	raster: Raster,
	set: ModelSet,
	onProgress?: (progress: OcrProgress) => void
): Promise<OcrResult> {
	if (inTauri()) {
		const { ocrPageNatively } = await import('./native');
		return ocrPageNatively(raster, set, onProgress);
	}
	const id = nextId++;
	return new Promise((resolve, reject) => {
		pending.set(id, { resolve, reject, onProgress });
		workerOf().postMessage({ id, raster, set } satisfies OcrRequest);
	});
}
