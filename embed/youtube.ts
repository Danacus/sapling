/**
 * The app's own YouTube player on a real HTTPS origin, driven over `postMessage`
 * (`src/lib/media/embed-protocol.ts`). Anyone may frame this page, so its query string is
 * hostile input.
 */

import {
	failEvent,
	parseCommand,
	readyEvent,
	timeEvent,
	type EmbedEvent
} from '$lib/media/embed-protocol';
import { youtubePlayer } from '$lib/media/youtube';
import { isVideoId } from '$lib/media/youtube-url';

/** A top-level document is its own parent. */
const framer = window.parent;
const framed = framer !== window;

/**
 * `'*'` because the framer's origin, `tauri://localhost`, cannot be named as a `targetOrigin`.
 * Nothing sent is private.
 */
function post(event: EmbedEvent): void {
	if (framed) framer.postMessage(event, '*');
}

function note(text: string): void {
	const el = document.getElementById('note');
	if (!el) return;
	el.textContent = text;
	el.hidden = false;
}

const mount = document.getElementById('player');
const videoId = new URLSearchParams(window.location.search).get('v') ?? '';

if (!mount) {
	post(failEvent('The YouTube player did not load.'));
} else if (!isVideoId(videoId)) {
	post(failEvent('That link does not name a YouTube video.'));
	note('This page plays one YouTube video, named by a ?v= parameter.');
} else {
	const player = youtubePlayer(mount, videoId, {
		onFail: (message) => post(failEvent(message))
	});

	player.onTime((ms) => post(timeEvent(ms, !player.paused())));

	// Listening before announcing readiness, so a command sent the instant the
	// app hears `ready` cannot arrive before there is anything to hear it.
	window.addEventListener('message', (event) => {
		// The framer and nobody else.
		if (event.source !== framer) return;

		const command = parseCommand(event.data);
		if (!command) return;

		if (command.type === 'play') player.play();
		else if (command.type === 'pause') player.pause();
		else player.seek(command.ms);
	});

	// "This page honours commands", not "YouTube is ready": the player queues until then.
	post(readyEvent());

	if (!framed)
		note('This page is the player Sapling embeds. It is playing the video you asked for.');
}
