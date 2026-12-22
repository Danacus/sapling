import { SvelteMap } from 'svelte/reactivity';

import { glossWords } from '$lib/llm';
import type { OcrLine } from '$lib/ocr';
import { getRomanizationMode } from '$lib/prefs';
import { annotateLines, harvestWords, type ReadingWord, type WordPosition } from '$lib/reading';
import { termKey } from '$lib/text';
import { errorMessage } from '$lib/errors';

import type { Vocabulary } from '../vocabulary.svelte';
import type { WordSource } from '../word-lookup.svelte';
import { forTarget, isUnsure, legendOf } from './printed-page';
import type { PageReader } from './page-reader.svelte';

export class PageWords implements WordSource {
	#reader: PageReader;
	#page: () => number;
	#vocabulary: Vocabulary;
	#mode = getRomanizationMode();
	#rolls = new Map<string, boolean>();
	/** Found meanings by `termKey`, for this open only. */
	#meanings = new SvelteMap<string, string>();
	finding = $state(false);
	error = $state('');

	readonly text = $derived.by(() => this.#reader.texts.get(this.#page()));
	readonly lines = $derived(this.text?.lines ?? []);
	readonly words = $derived.by(() => this.annotate(this.lines));
	readonly shown = $derived.by(() =>
		this.#mode === 'on' ? this.words : this.annotate(this.lines, this.#mode)
	);
	readonly legend = $derived(legendOf(this.words));
	readonly unsure = $derived(this.lines.filter(isUnsure).length);
	readonly missing = $derived(
		harvestWords(this.lines.map(({ text }, i) => ({ text, words: this.words[i] })))
	);
	readonly unglossed = $derived.by(() =>
		this.missing.filter((word) => !this.#meanings.has(termKey(word.term)))
	);

	constructor(reader: PageReader, page: () => number, vocabulary: Vocabulary) {
		this.#reader = reader;
		this.#page = page;
		this.#vocabulary = vocabulary;
	}

	/** Lines of any page as words, only those in the target's script tappable. */
	annotate(lines: readonly OcrLine[], mode: 'on' | 'off' | 'adaptive' = 'on'): ReadingWord[][] {
		const { tokenize, lang } = this.#vocabulary;
		return annotateLines(
			lines.map((line) => line.text),
			tokenize,
			this.#vocabulary.context(mode, this.#rolls)
		).map((words) => forTarget(words, lang));
	}

	exact(line: number): readonly ReadingWord[] {
		return this.words[line] ?? [];
	}

	sentence({ line }: WordPosition): string {
		return this.lines[line]?.text ?? '';
	}

	suggest({ text }: Pick<ReadingWord, 'text'>): string | undefined {
		return this.#meanings.get(termKey(text));
	}

	async findMeanings(): Promise<void> {
		if (this.finding) return;
		this.finding = true;
		this.error = '';
		try {
			const glossed = await glossWords({
				words: this.unglossed.map(({ term, sentence }) => ({ term, sentence }))
			});
			for (const { term, meaning } of glossed) {
				if (meaning.trim()) this.#meanings.set(termKey(term), meaning.trim());
			}
		} catch (cause) {
			this.error = errorMessage(cause, 'Could not find those meanings.');
		} finally {
			this.finding = false;
		}
	}
}
