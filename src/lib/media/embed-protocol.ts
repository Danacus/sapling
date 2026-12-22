/**
 * The messages between the app and the hosted YouTube page (`embed/`), which exists because
 * YouTube refuses a player to `tauri://localhost` (error 153). They carry `Player`, not
 * YouTube's API.
 */

import { isVideoId } from './youtube-url';

/**
 * Bump it when a message changes shape: the page and the app are deployed separately, and an
 * ignored mismatch is at least visible.
 */
export const EMBED_PROTOCOL = 'sapling/youtube-embed@1';

export type EmbedCommand =
	| { protocol: typeof EMBED_PROTOCOL; type: 'play' }
	| { protocol: typeof EMBED_PROTOCOL; type: 'pause' }
	| { protocol: typeof EMBED_PROTOCOL; type: 'seek'; ms: number };

export type EmbedEvent =
	| { protocol: typeof EMBED_PROTOCOL; type: 'ready' }
	| { protocol: typeof EMBED_PROTOCOL; type: 'time'; ms: number; playing: boolean }
	| { protocol: typeof EMBED_PROTOCOL; type: 'fail'; message: string };

export function playCommand(): EmbedCommand {
	return { protocol: EMBED_PROTOCOL, type: 'play' };
}

export function pauseCommand(): EmbedCommand {
	return { protocol: EMBED_PROTOCOL, type: 'pause' };
}

export function seekCommand(ms: number): EmbedCommand {
	return { protocol: EMBED_PROTOCOL, type: 'seek', ms: Math.max(0, Math.round(ms)) };
}

/**
 * The document loaded and honours commands. An app that never hears it gives up on the page.
 */
export function readyEvent(): EmbedEvent {
	return { protocol: EMBED_PROTOCOL, type: 'ready' };
}

export function timeEvent(ms: number, playing: boolean): EmbedEvent {
	return { protocol: EMBED_PROTOCOL, type: 'time', ms: Math.max(0, Math.round(ms)), playing };
}

export function failEvent(message: string): EmbedEvent {
	return { protocol: EMBED_PROTOCOL, type: 'fail', message };
}

export function parseCommand(data: unknown): EmbedCommand | undefined {
	const message = tagged(data);
	if (!message) return undefined;

	switch (message.type) {
		case 'play':
			return playCommand();
		case 'pause':
			return pauseCommand();
		case 'seek':
			return isPosition(message.ms) ? seekCommand(message.ms) : undefined;
		default:
			return undefined;
	}
}

export function parseEvent(data: unknown): EmbedEvent | undefined {
	const message = tagged(data);
	if (!message) return undefined;

	switch (message.type) {
		case 'ready':
			return readyEvent();
		case 'time':
			return isPosition(message.ms) && typeof message.playing === 'boolean'
				? timeEvent(message.ms, message.playing)
				: undefined;
		case 'fail':
			return typeof message.message === 'string' ? failEvent(message.message) : undefined;
		default:
			return undefined;
	}
}

/**
 * The page's URL for a video and the origin to post to; `undefined` for a base that is not
 * http(s) or a bad id.
 */
export function embedFrameUrl(
	base: string,
	videoId: string
): { src: string; origin: string } | undefined {
	if (!isVideoId(videoId)) return undefined;

	let url: URL;
	try {
		url = new URL(base);
	} catch {
		return undefined;
	}
	if (url.protocol !== 'https:' && url.protocol !== 'http:') return undefined;

	// `set`, not `append`: a base that already carries a `v` is a copy-paste of a
	// page URL, and the id this call is about is the only one that may survive.
	url.searchParams.set('v', videoId);
	return { src: url.toString(), origin: url.origin };
}

function tagged(data: unknown): ({ type: string } & Record<string, unknown>) | undefined {
	if (typeof data !== 'object' || data === null) return undefined;
	const message = data as Record<string, unknown>;
	if (message.protocol !== EMBED_PROTOCOL || typeof message.type !== 'string') return undefined;
	return { ...message, type: message.type };
}

function isPosition(value: unknown): value is number {
	return typeof value === 'number' && Number.isFinite(value);
}
