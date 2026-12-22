/**
 * `Player` over the hosted embed page (`embed-protocol.ts`). The clock is what the page last
 * announced, and commands queue until it is ready.
 */

import {
	embedFrameUrl,
	parseEvent,
	pauseCommand,
	playCommand,
	seekCommand,
	type EmbedCommand
} from './embed-protocol';
import { deadPlayer, type Player } from './player';
import type { YouTubeOptions } from './youtube';

/** A cross-origin iframe reports no load error, so silence is the only signal. */
const LOAD_TIMEOUT_MS = 10_000;

const NO_PLAYER = 'The YouTube player did not load.';

/**
 * Mounts the embed page inside `el`. Fails through `onFail` asynchronously, since the reader
 * calls this from the effect that renders `el`.
 */
export function framedYouTubePlayer(
	el: HTMLElement,
	videoId: string,
	embedUrl: string,
	options: YouTubeOptions = {}
): Player {
	const listeners = new Set<(ms: number) => void>();

	let destroyed = false;
	let ready = false;
	let playing = false;

	let pendingMs = 0;
	let wantPlay = false;
	let lastMs = 0;

	const now = () => (ready ? lastMs : pendingMs);

	const announce = () => {
		const ms = now();
		for (const listener of listeners) listener(ms);
	};

	const fail = (message: string) => {
		if (destroyed) return;
		options.onFail?.(message);
	};

	const frame = embedFrameUrl(embedUrl, videoId);
	if (!frame) {
		queueMicrotask(() => fail(NO_PLAYER));
		return deadPlayer();
	}

	const iframe = document.createElement('iframe');
	iframe.src = frame.src;
	// Named for a screen reader, which finds a frame and would otherwise announce
	// a URL. The player inside it names the video itself.
	iframe.title = 'YouTube video';
	iframe.width = '100%';
	iframe.height = '100%';
	// A nested frame gets only what its parent grants.
	iframe.allow = 'autoplay; encrypted-media; picture-in-picture; fullscreen';
	iframe.allowFullscreen = true;
	el.replaceChildren(iframe);

	const post = (command: EmbedCommand) => {
		// The origin is named: a redirect could put another document in this frame.
		iframe.contentWindow?.postMessage(command, frame.origin);
	};

	const timer = setTimeout(() => fail(NO_PLAYER), LOAD_TIMEOUT_MS);

	const onMessage = (event: MessageEvent) => {
		if (destroyed) return;
		// Every frame and extension posts here, and the frame may no longer show what was put in
		// it.
		if (event.source !== iframe.contentWindow || event.origin !== frame.origin) return;

		const message = parseEvent(event.data);
		if (!message) return;

		switch (message.type) {
			case 'ready':
				clearTimeout(timer);
				ready = true;
				// Or the announcement below would say 0 and the highlight fall back to the first line.
				lastMs = pendingMs;
				if (pendingMs > 0) post(seekCommand(pendingMs));
				if (wantPlay) post(playCommand());
				announce();
				break;
			case 'time':
				lastMs = message.ms;
				playing = message.playing;
				announce();
				break;
			case 'fail':
				clearTimeout(timer);
				fail(message.message);
				break;
		}
	};
	window.addEventListener('message', onMessage);

	return {
		currentTime: now,
		seek(ms) {
			const at = Math.max(0, ms);
			pendingMs = at;
			// The highlight follows this, and must not wait a round trip.
			if (ready) {
				lastMs = at;
				post(seekCommand(at));
			}
			announce();
		},
		play() {
			wantPlay = true;
			if (ready) post(playCommand());
		},
		pause() {
			wantPlay = false;
			if (ready) post(pauseCommand());
		},
		paused: () => (ready ? !playing : !wantPlay),
		onTime(cb) {
			listeners.add(cb);
			cb(now());
			return () => listeners.delete(cb);
		},
		destroy() {
			destroyed = true;
			ready = false;
			clearTimeout(timer);
			window.removeEventListener('message', onMessage);
			listeners.clear();
			iframe.remove();
		}
	};
}
