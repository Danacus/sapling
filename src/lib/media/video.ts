/**
 * `Player` over a `<video>`, which plays audio files too. `timeupdate` fires only while
 * playing, hence the seek and pause events.
 */

import type { Player } from './player';

const MOVED = ['timeupdate', 'seeking', 'seeked', 'play', 'pause', 'ratechange'] as const;

export function videoPlayer(el: HTMLVideoElement): Player {
	const listeners = new Set<(ms: number) => void>();

	const now = () => Math.round(el.currentTime * 1000);
	const announce = () => {
		const ms = now();
		for (const listener of listeners) listener(ms);
	};

	for (const type of MOVED) el.addEventListener(type, announce);

	return {
		currentTime: now,
		seek(ms) {
			// Browsers disagree about a negative time.
			el.currentTime = Math.max(0, ms) / 1000;
		},
		play() {
			// Autoplay policy may refuse it; the native controls are still there.
			void el.play().catch(() => undefined);
		},
		pause() {
			el.pause();
		},
		paused: () => el.paused,
		onTime(cb) {
			listeners.add(cb);
			cb(now());
			return () => listeners.delete(cb);
		},
		destroy() {
			for (const type of MOVED) el.removeEventListener(type, announce);
			listeners.clear();
		}
	};
}
