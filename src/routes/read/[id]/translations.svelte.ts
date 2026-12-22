import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import { translateLine } from '$lib/llm';
import type { ReadingText } from '$lib/types';
import { errorMessage } from '$lib/errors';

/** Calls in flight when a whole page is asked for; more gets rate-limited. */
const CONCURRENCY = 3;

export type Translation = { state: 'loading' | 'done' | 'error'; text: string };

/** Segment translations by segment index, for this open only. Hiding one keeps it. */
export class Translations {
	#text: ReadingText;
	#answers = new SvelteMap<number, Translation>();
	#shown = new SvelteSet<number>();

	constructor(text: ReadingText) {
		this.#text = text;
	}

	shown(segment: number): Translation | undefined {
		return this.#shown.has(segment) ? this.#answers.get(segment) : undefined;
	}

	allShown(segments: readonly number[]): boolean {
		return segments.length > 0 && segments.every((i) => this.#shown.has(i));
	}

	toggle(segments: readonly number[]): void {
		if (this.allShown(segments)) for (const i of segments) this.#shown.delete(i);
		else void this.#show(segments);
	}

	async #show(segments: readonly number[]): Promise<void> {
		const queue = segments.filter((i) => {
			const had = this.#answers.get(i);
			return !had || had.state === 'error';
		});
		for (const i of queue) this.#answers.set(i, { state: 'loading', text: 'Translating…' });
		for (const i of segments) this.#shown.add(i);

		const { title } = this.#text;
		const work = async () => {
			for (let i = queue.shift(); i !== undefined; i = queue.shift()) {
				const source = this.#text.segments[i].text;
				try {
					const text = source.trim() && (await translateLine({ text: source, title }));
					this.#answers.set(i, { state: 'done', text });
				} catch (cause) {
					const text = errorMessage(cause, 'Could not translate that line.');
					this.#answers.set(i, { state: 'error', text });
				}
			}
		};
		await Promise.all(Array.from({ length: CONCURRENCY }, work));
	}
}
