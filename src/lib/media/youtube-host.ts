/**
 * Picks the YouTube player: direct in a browser, framed on a Tauri host, whose origin YouTube
 * refuses. Static imports, because the reader builds its player synchronously.
 */

import { inTauri } from '$lib/platform';

import { YOUTUBE_EMBED_URL } from './embed-url';
import { deadPlayer, type Player } from './player';
import { youtubePlayer, type YouTubeOptions } from './youtube';
import { framedYouTubePlayer } from './youtube-framed';

const NOT_CONFIGURED =
	'YouTube playback in the desktop app needs the embed page configured (VITE_YOUTUBE_EMBED_URL); this build has none. The text is still here to read.';

export function youtubePlayerForHost(
	el: HTMLElement,
	videoId: string,
	options: YouTubeOptions = {}
): Player {
	if (!inTauri()) return youtubePlayer(el, videoId, options);

	if (!YOUTUBE_EMBED_URL) {
		// Synchronously, this would unmount the element the calling effect is rendering.
		queueMicrotask(() => options.onFail?.(NOT_CONFIGURED));
		return deadPlayer();
	}

	return framedYouTubePlayer(el, videoId, YOUTUBE_EMBED_URL, options);
}
