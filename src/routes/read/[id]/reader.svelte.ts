import { goto } from '$app/navigation';
import { page } from '$app/state';

import { setTextMedia } from '$lib/db';
import { fileMedia, forgetFile, recordingsOf, type FileMedia } from '$lib/media';
import { getRomanizationMode } from '$lib/prefs';
import {
	annotateLines,
	paginate,
	pieceOffset,
	piecesOfSegment,
	sentenceAt,
	type WordPosition
} from '$lib/reading';
import { usesInterWordSpaces } from '$lib/text';
import type { ReadingText } from '$lib/types';

import type { Vocabulary } from '../vocabulary.svelte';
import type { WordSource } from '../word-lookup.svelte';
import { FollowPlayer } from './player.svelte';

/**
 * One open text: its annotated lines, and which of them are on screen. Paged,
 * that is a page; following a recording, the line being spoken.
 */
export class Reader implements WordSource {
	text = $state.raw() as ReadingText;
	readonly player: FollowPlayer;
	#vocabulary: Vocabulary;
	#mode = getRomanizationMode();
	#rolls = new Map<string, boolean>();

	readonly segments = $derived(this.text.segments);
	#pagination = $derived(paginate(this.segments));
	readonly pieces = $derived(this.#pagination.pieces);
	/** The whole text, not the page: `WordPosition`s and the adaptive rolls are text-wide. */
	readonly words = $derived.by(() =>
		annotateLines(
			this.pieces.map((piece) => piece.text),
			this.#vocabulary.tokenize,
			this.#vocabulary.context(this.#mode, this.#rolls)
		)
	);

	readonly following = $derived.by(
		() => this.player.followable && page.url.searchParams.get('view') !== 'text'
	);
	readonly pageCount = $derived(Math.max(1, this.#pagination.pages.length));
	/** From `?p=`, 1-based there, clamped: a stale link lands on the last page. */
	readonly pageIndex = $derived.by(() => {
		const asked = Math.trunc(Number(page.url.searchParams.get('p') ?? 1)) || 1;
		return Math.min(Math.max(asked, 1), this.pageCount) - 1;
	});
	readonly range = $derived.by(() =>
		this.following
			? piecesOfSegment(this.pieces, this.player.line)
			: (this.#pagination.pages[this.pageIndex] ?? { start: 0, end: 0 })
	);
	readonly shownSegments = $derived([
		...new Set(this.pieces.slice(this.range.start, this.range.end).map((piece) => piece.segment))
	]);
	/** What joins two cues: from the whole text, so every page is spaced alike. */
	#gap = $derived(
		usesInterWordSpaces(this.segments.map((segment) => segment.text).join('')) ? ' ' : ''
	);

	constructor(text: ReadingText, vocabulary: Vocabulary) {
		this.text = text;
		this.#vocabulary = vocabulary;
		this.player = new FollowPlayer(() => this.text);
	}

	get title(): string {
		return this.text.title;
	}

	exact(line: number) {
		const piece = this.pieces[line];
		if (!piece) return [];
		return annotateLines(
			[piece.text],
			this.#vocabulary.tokenize,
			this.#vocabulary.context('on')
		)[0];
	}

	sentence({ line, offset }: WordPosition): string {
		const piece = this.pieces[line];
		return piece
			? sentenceAt(this.segments[piece.segment].text, pieceOffset(this.pieces, line) + offset)
			: '';
	}

	/** What goes before piece `i` on this page: pieces of one segment run straight on. */
	joinBefore(i: number): string | 'paragraph' {
		const { segment } = this.pieces[i];
		if (i === this.range.start || this.pieces[i - 1]?.segment === segment) return '';
		return this.segments[segment].start === undefined ? 'paragraph' : this.#gap;
	}

	endsSegment(i: number): boolean {
		return i === this.range.end - 1 || this.pieces[i + 1]?.segment !== this.pieces[i].segment;
	}

	async setView(view: 'follow' | 'text'): Promise<void> {
		// Coming back to the video is also the retry of a failed load.
		if (view === 'follow') this.player.error = '';
		await this.#go({ view: view === 'text' ? 'text' : undefined, p: undefined });
	}

	async turnTo(number: number): Promise<void> {
		await this.#go({ p: number > 1 ? String(number) : undefined });
		window.scrollTo({ top: 0 });
	}

	/** Replaces: Back belongs to the library, not to every page turned. */
	async #go(params: Record<string, string | undefined>): Promise<void> {
		const url = new URL(page.url);
		for (const [name, value] of Object.entries(params)) {
			if (value === undefined) url.searchParams.delete(name);
			else url.searchParams.set(name, value);
		}
		await goto(url, { replaceState: true, noScroll: true });
	}

	async setRecording(
		videoId: string | undefined,
		file: File | FileMedia | undefined
	): Promise<void> {
		const picked = file instanceof File ? file : undefined;
		const media = recordingsOf(videoId, file instanceof File ? fileMedia(file) : file);
		await setTextMedia(this.text.id, media);
		if (picked) this.player.choose(picked);
		else if (!file) {
			forgetFile(this.text.id);
			this.player.file = undefined;
		}
		this.player.error = '';
		this.text = { ...this.text, media };
	}
}
