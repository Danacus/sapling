/**
 * `Player` over YouTube's IFrame API, imported by both the app and `embed/`. The API arrives
 * late, so commands queue until ready; it reports no time, so the clock is polled while
 * playing.
 */

import type { Player } from './player';
import { playerErrorMessage } from './youtube-error';

/* Hand-written: only what is called below. */

interface YTPlayer {
	getCurrentTime(): number;
	seekTo(seconds: number, allowSeekAhead: boolean): void;
	playVideo(): void;
	pauseVideo(): void;
	destroy(): void;
}

interface YTPlayerOptions {
	host?: string;
	videoId: string;
	width?: string;
	height?: string;
	playerVars?: Record<string, number>;
	events?: {
		onReady?: () => void;
		onStateChange?: (event: { data: number }) => void;
		onError?: (event: { data: number }) => void;
	};
}

interface YTApi {
	Player: new (el: HTMLElement, options: YTPlayerOptions) => YTPlayer;
	PlayerState: { PLAYING: number };
}

declare global {
	interface Window {
		YT?: YTApi;
		onYouTubeIframeAPIReady?: () => void;
	}
}

const POLL_MS = 250;

/**
 * A blocker may fire no `onerror`, so a timeout covers both a script that never loads and one
 * that never calls back.
 */
const LOAD_TIMEOUT_MS = 10_000;

/** The one load, shared by every player on the page. Cleared on failure so a later open retries. */
let apiPromise: Promise<YTApi> | undefined;

/** `onYouTubeIframeAPIReady` is a global, so any existing one is called through. */
function loadApi(): Promise<YTApi> {
	if (apiPromise) return apiPromise;

	apiPromise = new Promise<YTApi>((resolve, reject) => {
		if (window.YT?.Player) {
			resolve(window.YT);
			return;
		}

		const timer = setTimeout(() => {
			apiPromise = undefined;
			reject(new Error('The YouTube player did not load.'));
		}, LOAD_TIMEOUT_MS);

		const previous = window.onYouTubeIframeAPIReady;
		window.onYouTubeIframeAPIReady = () => {
			previous?.();
			clearTimeout(timer);
			if (window.YT?.Player) resolve(window.YT);
			else {
				apiPromise = undefined;
				reject(new Error('The YouTube player did not load.'));
			}
		};

		const script = document.createElement('script');
		script.src = 'https://www.youtube.com/iframe_api';
		script.async = true;
		script.onerror = () => {
			clearTimeout(timer);
			apiPromise = undefined;
			reject(new Error('The YouTube player could not be reached.'));
		};
		document.head.appendChild(script);
	});

	return apiPromise;
}

export interface YouTubeOptions {
	/** Called when there will be no picture: the API never arrived, or the player failed. */
	onFail?: (message: string) => void;
}

/**
 * Mounts a video inside `el`. The API replaces the element it is handed, so it gets a child
 * made here and never Svelte's own node.
 */
export function youtubePlayer(
	el: HTMLElement,
	videoId: string,
	options: YouTubeOptions = {}
): Player {
	const listeners = new Set<(ms: number) => void>();

	let api: YTApi | undefined;
	let yt: YTPlayer | undefined;
	/** The object exists before its methods work: calling one before `onReady` throws. */
	let ready = false;
	let destroyed = false;
	let poll: ReturnType<typeof setInterval> | undefined;

	let pendingMs = 0;
	let wantPlay = false;
	/** `getPlayerState()` throws before ready, so the pushed state is mirrored. */
	let playing = false;

	const now = () => (ready && yt ? Math.round(yt.getCurrentTime() * 1000) : pendingMs);

	const announce = () => {
		const ms = now();
		for (const listener of listeners) listener(ms);
	};

	const stopPolling = () => {
		if (poll !== undefined) clearInterval(poll);
		poll = undefined;
	};

	const startPolling = () => {
		if (poll !== undefined) return;
		poll = setInterval(announce, POLL_MS);
	};

	const mount = document.createElement('div');
	el.replaceChildren(mount);

	void loadApi()
		.then((loaded) => {
			// The reader tore the view down while the script was in flight: build
			// nothing, because there is nothing left to build it in.
			if (destroyed) return;
			api = loaded;

			yt = new api.Player(mount, {
				host: 'https://www.youtube-nocookie.com',
				videoId,
				width: '100%',
				height: '100%',
				// `fs: 0` because the reader's own fullscreen keeps the caption.
				playerVars: { playsinline: 1, rel: 0, controls: 1, fs: 0 },
				events: {
					onReady: () => {
						if (destroyed || !yt) return;
						ready = true;
						if (pendingMs > 0) yt.seekTo(pendingMs / 1000, true);
						if (wantPlay) yt.playVideo();
						announce();
					},
					onStateChange: (event) => {
						if (destroyed) return;
						playing = event.data === api?.PlayerState.PLAYING;
						if (playing) startPolling();
						else stopPolling();
						announce();
					},
					// An errored player just stops: no state change, no exception.
					onError: (event) => {
						if (destroyed) return;
						stopPolling();
						options.onFail?.(playerErrorMessage(event.data));
					}
				}
			});
		})
		.catch((cause: unknown) => {
			if (destroyed) return;
			options.onFail?.(cause instanceof Error ? cause.message : 'The YouTube player did not load.');
		});

	return {
		currentTime: now,
		seek(ms) {
			const at = Math.max(0, ms);
			pendingMs = at;
			if (ready) yt?.seekTo(at / 1000, true);
			// A paused player seeking in its buffer reports nothing.
			announce();
		},
		play() {
			wantPlay = true;
			if (ready) yt?.playVideo();
		},
		pause() {
			wantPlay = false;
			if (ready) yt?.pauseVideo();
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
			stopPolling();
			listeners.clear();
			// Throws when the iframe has already gone.
			try {
				yt?.destroy();
			} catch {
				/* already gone */
			}
			yt = undefined;
		}
	};
}
