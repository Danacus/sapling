import { goto } from '$app/navigation';
import { onDestroy } from 'svelte';

import { addText, importSource } from '$lib/db';
import { newUuid } from '$lib/device';
import { rememberFile } from '$lib/media';
import type { ImportedSource, ReadingText } from '$lib/types';
import { errorMessage } from '$lib/errors';

const NOTHING: ImportedSource = { cues: 0, durationMs: 0, segments: [] };

export class SourceCut {
	#source: () => string;
	#cut = $state.raw({ source: '', result: NOTHING });

	constructor(source: () => string) {
		this.#source = source;
		$effect(() => {
			const text = source();
			let stale = false;
			importSource(text).then(
				(result) => {
					if (!stale) this.#cut = { source: text, result };
				},
				() => {}
			);
			return () => {
				stale = true;
			};
		});
	}

	get result(): ImportedSource {
		return this.#cut.result;
	}

	get settled(): boolean {
		return this.#cut.source === this.#source();
	}

	async latest(): Promise<ImportedSource> {
		return this.settled ? this.result : importSource(this.#source());
	}
}

export class Importer {
	adding = $state(false);
	error = $state('');
	#left = false;

	constructor() {
		onDestroy(() => {
			this.#left = true;
		});
	}

	async save(draft: Pick<ReadingText, 'title' | 'segments' | 'media'>, file?: File): Promise<void> {
		this.error = '';
		this.adding = true;
		const text: ReadingText = {
			id: newUuid(),
			source: 'imported',
			createdAt: Date.now(),
			...draft
		};
		try {
			await addText(text);
			if (file) rememberFile(text.id, file);
			if (!this.#left) await goto(`/read/${text.id}`);
		} catch (cause) {
			this.error = errorMessage(cause, 'Could not import that.');
		} finally {
			this.adding = false;
		}
	}
}
