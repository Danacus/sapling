import { addWords, markWord } from '$lib/db';
import { lookUpWord, type GlossEntry } from '$lib/llm';
import { lookedUpGloss, offsetOf, wordAt, type ReadingWord, type WordPosition } from '$lib/reading';
import { termKey } from '$lib/text';
import { errorMessage } from '$lib/errors';
import { stepWord } from '$lib/ui/word-nav';

import type { Vocabulary } from './vocabulary.svelte';

/** The text a word is looked up in: a stored text, or a printed page. */
export interface WordSource {
	readonly words: readonly (readonly ReadingWord[])[];
	readonly range?: { start: number; end: number };
	readonly title?: string;
	/** A line with every reading, whatever the learner's setting hides. */
	exact(line: number): readonly ReadingWord[];
	/** What a lookup travels with, so a word comes back in the sense it is used in. */
	sentence(at: WordPosition): string;
	suggest?(word: ReadingWord): string | undefined;
}

/**
 * The open word: its card's fields, the paid lookup and the writes. Held as a
 * position, so after an add the card shows the word's new status.
 */
export class WordLookup {
	picked = $state.raw<WordPosition>();
	meaning = $state('');
	reading = $state('');
	lookingUp = $state(false);
	saving = $state(false);
	error = $state('');
	note = $state('');
	/** Looked-up words, for this open only. */
	#answers = $state.raw<GlossEntry[]>([]);
	#vocabulary: Vocabulary;
	#source: WordSource;
	#onpick?: (word: ReadingWord) => void;

	readonly open = $derived.by(() => {
		if (!this.picked) return undefined;
		const { line, offset } = this.picked;
		const words = this.#source.exact(line);
		const hit = wordAt(words, offset);
		if (!hit?.word.key) return undefined;
		return { line, index: hit.index, offset: offsetOf(words, hit.index), word: hit.word };
	});
	readonly answer = $derived.by(() => this.open && lookedUpGloss(this.open.word, this.#answers));

	constructor(vocabulary: Vocabulary, source: WordSource, onpick?: (word: ReadingWord) => void) {
		this.#vocabulary = vocabulary;
		this.#source = source;
		this.#onpick = onpick;
	}

	pick(at: WordPosition): void {
		this.picked = at;
		this.error = '';
		this.note = '';
		const word = this.open?.word;
		if (!word) return;
		this.meaning = this.answer?.meaning ?? this.#source.suggest?.(word) ?? '';
		this.reading = word.reading ?? this.answer?.reading ?? '';
		this.#onpick?.(word);
	}

	close(): void {
		this.picked = undefined;
	}

	step(direction: 1 | -1): void {
		if (!this.open) return;
		const { words, range } = this.#source;
		const next = stepWord(words, { line: this.open.line, word: this.open.index }, direction, range);
		if (next) this.pick({ line: next.line, offset: offsetOf(words[next.line], next.word) });
	}

	async lookUp(): Promise<void> {
		const asked = this.picked;
		if (!this.open || this.lookingUp) return;
		const { word } = this.open;
		this.lookingUp = true;
		this.error = '';
		try {
			const entry = await lookUpWord({
				term: word.text,
				sentence: this.#source.sentence(this.open) || word.text,
				title: this.#source.title
			});
			this.#answers = [...this.#answers, entry];
			if (this.picked !== asked) return;
			// Only into fields still empty: the learner's own typing stands.
			this.meaning = this.meaning.trim() ? this.meaning : entry.meaning;
			this.reading = this.reading.trim() ? this.reading : (entry.reading ?? '');
		} catch (cause) {
			if (this.picked === asked) this.error = errorMessage(cause, 'Could not look that word up.');
		} finally {
			this.lookingUp = false;
		}
	}

	async add(): Promise<void> {
		const word = this.open?.word;
		const meaning = this.meaning.trim();
		const reading = this.reading.trim();
		if (!word || !meaning) return;
		await this.#save('Could not add that word.', async () => {
			const { summary } = await addWords([
				{ term: word.text, meaning, ...(reading ? { romanization: reading } : {}) }
			]);
			// The card is the status now: a mark left behind would outlive it.
			if (word.status === 'known') await this.#unmark(word);
			return summary;
		});
	}

	async unmark(): Promise<void> {
		const word = this.open?.word;
		if (word) await this.#save('Could not save that.', () => this.#unmark(word));
	}

	async #save(failure: string, write: () => Promise<string | void>): Promise<void> {
		if (this.saving) return;
		this.saving = true;
		this.error = '';
		try {
			this.note = (await write()) ?? '';
			await this.#vocabulary.refresh();
		} catch (cause) {
			this.error = errorMessage(cause, failure);
		} finally {
			this.saving = false;
		}
	}

	/** Marks are stored under the spelling they were made with, not this text's. */
	async #unmark(word: ReadingWord): Promise<void> {
		const stored = this.#vocabulary.knownTerms.find((term) => termKey(term) === word.key);
		await markWord(stored ?? word.text, false);
	}
}
