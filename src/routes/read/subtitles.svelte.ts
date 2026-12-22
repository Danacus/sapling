import { onDestroy } from 'svelte';

import { importSource } from '$lib/db';
import type { CaptionTrack } from '$lib/media';
import { isBusy, startTask } from '$lib/tasks';
import { taskStore } from '$lib/tasks/store.svelte';

import { isTimed } from './compose';
import { SourceCut } from './importing.svelte';

export type Origin = 'youtube' | 'transcribed' | 'uploaded';

/**
 * The one slot a video's timed text comes from. Only the learner fills or
 * empties it; a task's result lands only while the slot still waits on that task.
 */
export class SubtitleSlot {
	source = $state.raw<{ origin: Origin; name: string; text: string }>();
	#problem = $state('');
	#awaiting = $state.raw<string>();
	readonly #task = $derived(taskStore.byId(this.#awaiting));
	readonly error = $derived(this.#problem || (this.#task?.error ?? ''));
	readonly cut = new SourceCut(() => this.source?.text ?? '');
	readonly timed = $derived(isTimed(this.cut.result.segments));
	readonly waitingFor = $derived(isBusy(this.#task) ? this.#task?.kind : undefined);

	constructor() {
		onDestroy(() => (this.#awaiting = undefined));
	}

	fill(origin: Origin, name: string, text: string): void {
		this.clear();
		this.source = { origin, name, text };
	}

	clear(): void {
		this.#awaiting = undefined;
		this.source = undefined;
		this.#problem = '';
	}

	async upload(file: File): Promise<void> {
		this.#problem = '';
		try {
			const text = await file.text();
			if ((await importSource(text)).format) this.fill('uploaded', file.name, text);
			else this.#problem = 'That file has no timings. Plain text goes under Text.';
		} catch {
			this.#problem = 'Could not read that file.';
		}
	}

	fetchTrack(videoId: string, track: CaptionTrack): void {
		this.#problem = '';
		const id = startTask('captions', { videoId, ...track }, ({ text }) => {
			if (this.#awaiting === id) this.fill('youtube', `YouTube captions · ${track.lang}`, text);
		});
		this.#awaiting = id;
	}

	transcribe(file: File, tag: string): void {
		this.#problem = '';
		const id = startTask('transcribe', { file, tag }, ({ text }) => {
			if (this.#awaiting === id) this.fill('transcribed', `Transcribed from ${file.name}`, text);
		});
		this.#awaiting = id;
	}
}
