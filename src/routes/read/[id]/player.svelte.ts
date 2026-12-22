import { untrack } from 'svelte';

import {
	crossedPause,
	fileOf,
	firstTimed,
	nextTimed,
	objectUrl,
	pauseAt,
	playing,
	prefersFile,
	prevTimed,
	rememberFile,
	segmentAt,
	setPrefersFile,
	startOf,
	takeFile,
	videoPlayer,
	youtubeOf,
	youtubePlayerForHost,
	type Player
} from '$lib/media';
import type { ReadingText } from '$lib/types';

/** Wider than one ~250 ms clock sample, so one always lands before the boundary. */
const PAUSE_LOOKAHEAD_MS = 400;
/** Stop this early, so the next line's first sound never arrives. */
const PAUSE_LEAD_MS = 80;

/** The recording a text is followed with, and the line it is on. */
export class FollowPlayer {
	#text: () => ReadingText;
	/** A recording is never stored, only its name: the file is held for this session. */
	file = $state.raw<File>();
	src = $state('');
	error = $state('');
	paused = $state(true);
	autoPause = $state(false);
	#preferFile = $state(false);
	#ms = $state(0);

	#player: Player | undefined;
	#lastMs = 0;
	#pauseTimer: ReturnType<typeof setTimeout> | undefined;
	/** The line auto-pause last stopped on, so pressing play does not stop there again. */
	#pausedOn = -1;

	#segments = $derived.by(() => this.#text().segments);
	#media = $derived.by(() => this.#text().media);
	readonly kind = $derived(playing(this.#media, this.#preferFile));
	readonly videoId = $derived(youtubeOf(this.#media) ?? '');
	readonly fileName = $derived(fileOf(this.#media)?.name);
	readonly hasBoth = $derived(this.videoId !== '' && this.fileName !== undefined);
	readonly timed = $derived(firstTimed(this.#segments) >= 0);
	readonly followable = $derived(this.kind !== undefined && this.timed);
	readonly playable = $derived(this.kind === 'youtube' ? this.error === '' : this.src !== '');
	/** The line being spoken, `-1` before the first. */
	readonly line = $derived(segmentAt(this.#segments, this.#ms));
	readonly previousLine = $derived(prevTimed(this.#segments, this.line));
	readonly nextLine = $derived(nextTimed(this.#segments, this.line));

	constructor(text: () => ReadingText) {
		this.#text = text;
		this.file = takeFile(text().id);
		this.#preferFile = prefersFile(text().id);
		$effect(() => {
			if (!this.file) return;
			const { url, revoke } = objectUrl(this.file);
			this.src = url;
			return () => {
				this.src = '';
				revoke();
			};
		});
	}

	get preferFile(): boolean {
		return this.#preferFile;
	}

	set preferFile(on: boolean) {
		this.#preferFile = on;
		this.error = '';
		setPrefersFile(this.#text().id, on);
	}

	choose(file: File): void {
		this.file = file;
		rememberFile(this.#text().id, file);
	}

	readonly video = (el: HTMLVideoElement) => this.#attach(() => videoPlayer(el));

	youtube(videoId: string) {
		return (el: HTMLElement) =>
			this.#attach(() =>
				youtubePlayerForHost(el, videoId, { onFail: (message) => (this.error = message) })
			);
	}

	#attach(build: () => Player) {
		// Untracked: `onTime` calls back at once, and nothing it reads may rebuild the player.
		return untrack(() => {
			const player = build();
			this.#player = player;
			this.#lastMs = player.currentTime();
			const stop = player.onTime((ms) => this.#tick(player, ms));
			return () => {
				clearTimeout(this.#pauseTimer);
				stop();
				player.destroy();
				this.#player = undefined;
				this.paused = true;
			};
		});
	}

	#tick(player: Player, ms: number): void {
		const before = this.#lastMs;
		this.#lastMs = ms;
		this.#ms = ms;
		this.paused = player.paused();
		clearTimeout(this.#pauseTimer);

		// Asked before `#pausedOn` resets, so the sample that carries a resumed
		// line into the next is not a second stop.
		const running = segmentAt(this.#segments, before);
		const crossed = running !== this.#pausedOn && crossedPause(this.#segments, running, before, ms);
		if (ms < before || this.line !== this.#pausedOn) this.#pausedOn = -1;
		if (!this.autoPause || this.paused) return;

		if (crossed) return this.#pauseAfter(running);
		const line = this.line;
		const at = line === this.#pausedOn ? undefined : pauseAt(this.#segments, line);
		if (at === undefined || at <= ms || at - ms > PAUSE_LOOKAHEAD_MS) return;
		// Samples are too far apart to wait for one past the boundary.
		this.#pauseTimer = setTimeout(
			() => {
				if (this.autoPause && !player.paused()) this.#pauseAfter(line);
			},
			Math.max(0, at - PAUSE_LEAD_MS - ms)
		);
	}

	#pauseAfter(line: number): void {
		this.#pausedOn = line;
		this.#player?.pause();
	}

	pause(): void {
		this.#player?.pause();
	}

	toggle(): void {
		if (!this.#player) return;
		if (this.#player.paused()) this.#player.play();
		else this.#player.pause();
		this.paused = this.#player.paused();
	}

	seekTo(line: number, andPlay = false): void {
		const at = startOf(this.#segments, line);
		if (!this.#player || at === undefined) return;
		clearTimeout(this.#pauseTimer);
		this.#pausedOn = -1;
		this.#player.seek(at);
		// Set here too: a paused player reports a seek a beat late.
		this.#lastMs = at;
		this.#ms = at;
		if (andPlay) this.#player.play();
		this.paused = this.#player.paused();
	}

	replay(): void {
		this.seekTo(this.line >= 0 ? this.line : this.nextLine, true);
	}
}
