/** A local recording read by the desktop host (`crates/sapling-media`), for a transcript. */
import type { Raster } from '$lib/ocr';
import { inTauri } from '$lib/platform';

interface MediaInfo {
	durationMs: number;
	/** 0 for a recording with no picture. */
	width: number;
	height: number;
	audio: boolean;
}

/** One IPC body: big enough to be quick, small enough not to stall the webview. */
const CHUNK_BYTES = 8 << 20;

const core = () => import('@tauri-apps/api/core');

async function probeHost(): Promise<boolean> {
	if (!inTauri()) return false;
	try {
		const { invoke } = await core();
		return await invoke<boolean>('media_status');
	} catch {
		return false;
	}
}

let available: Promise<boolean> | undefined;

export function mediaAvailable(): Promise<boolean> {
	available ??= probeHost();
	return available;
}

/** Copies the file to the host in chunks, since a webview has no path to give it. */
export async function stageMedia(
	id: string,
	file: Blob,
	onProgress: (done: number, total: number) => void,
	signal: AbortSignal
): Promise<void> {
	const { invoke } = await core();
	for (let offset = 0; offset < file.size; offset += CHUNK_BYTES) {
		signal.throwIfAborted();
		const chunk = new Uint8Array(await file.slice(offset, offset + CHUNK_BYTES).arrayBuffer());
		await invoke('media_stage', chunk, {
			headers: { 'sapling-media': id, 'sapling-offset': String(offset) }
		});
		onProgress(Math.min(offset + CHUNK_BYTES, file.size), file.size);
	}
}

export async function probeMedia(id: string): Promise<MediaInfo> {
	const { invoke } = await core();
	return invoke<MediaInfo>('media_probe', { id });
}

export async function mediaAudio(id: string, fromMs: number, toMs: number): Promise<Uint8Array> {
	const { invoke } = await core();
	return new Uint8Array(await invoke<ArrayBuffer>('media_audio', { id, fromMs, toMs }));
}

/** Part of one frame. The host answers width and height, then RGBA. */
export async function mediaFrame(
	id: string,
	atMs: number,
	rect: { x: number; y: number; width: number; height: number }
): Promise<Raster> {
	const { invoke } = await core();
	const bytes = new Uint8Array(await invoke<ArrayBuffer>('media_frame', { id, atMs, ...rect }));
	const head = new DataView(bytes.buffer, bytes.byteOffset, 8);
	return {
		width: head.getUint32(0, true),
		height: head.getUint32(4, true),
		data: bytes.subarray(8)
	};
}

export async function releaseMedia(id: string): Promise<void> {
	try {
		const { invoke } = await core();
		await invoke('media_release', { id });
	} catch {
		// The host sweeps its staging directory at the next start.
	}
}
