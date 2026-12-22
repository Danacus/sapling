/**
 * A YouTube video's caption tracks, through `crates/sapling-captions`. YouTube refuses the
 * app's origin, so a browser sends through a sandboxed frame and Tauri asks the host.
 */

import type { CaptionsListing, CaptionTrack } from '$lib/db/generated/index';
import type { Captions } from '$lib/db/generated/captions';
import { captions } from '$lib/db/wasm/sapling_core';
import { loadWindowCore } from '$lib/db/window-core';
import { inTauri } from '$lib/platform';
import { relayRequest } from './youtube-relay';
import { isVideoId } from './youtube-url';

export type { CaptionsListing, CaptionTrack };

export function listCaptions(videoId: string): Promise<CaptionsListing> {
	return call('listCaptions', { videoId }, 'captions_list');
}

export function fetchCaptions(videoId: string, track: CaptionTrack): Promise<string> {
	const { lang, name, auto } = track;
	return call('fetchCaptions', { videoId, track: { lang, name, auto } }, 'captions_fetch');
}

async function call<M extends keyof Captions>(
	method: M,
	args: Parameters<Captions[M]>[0],
	command: string
): Promise<Awaited<ReturnType<Captions[M]>>> {
	if (!isVideoId(args.videoId)) throw new Error('That is not a YouTube video id.');
	try {
		if (inTauri()) {
			// On its own statement: Vite would report a rejection inside the import's `.then` as a
			// chunk that failed to load.
			const { invoke } = await import('@tauri-apps/api/core');
			return await invoke<Awaited<ReturnType<Captions[M]>>>(command, args);
		}
		await loadWindowCore();
		const answer = await captions(method, JSON.stringify([args]), relayRequest);
		return JSON.parse(answer) as Awaited<ReturnType<Captions[M]>>;
	} catch (cause) {
		// Tauri and wasm both reject with the bare string Rust wrote for a human.
		if (cause instanceof Error) throw cause;
		throw new Error(typeof cause === 'string' ? cause : `${method} failed.`);
	}
}
