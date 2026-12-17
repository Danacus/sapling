/**
 * Presentation helpers shared by the library and its import forms: how a text
 * on the way in, or on the shelf, is described to the learner — and the two
 * URL facts the library page is, its open drawer and its filter.
 */

import { recommendationScore } from '$lib/reading';
import type { TextProgress } from '$lib/reading';
import type { ReadingText, Segment, SubtitleFormat } from '$lib/types';

/** A default title is a shelf label, and a first line can be a whole paragraph. */
export const TITLE_CHARS = 60;

export const FORMAT_NAMES: Record<SubtitleFormat, string> = {
	srt: 'SRT subtitles',
	vtt: 'WebVTT subtitles',
	'youtube-transcript': 'YouTube transcript',
	json3: 'YouTube captions'
};

/** The first non-blank line of the first segment, shortened to a label. */
export function firstLine(segments: readonly Segment[]): string {
	const line = (segments[0]?.text ?? '')
		.split('\n')
		.map((part) => part.trim())
		.find(Boolean);
	if (!line) return '';
	const chars = [...line];
	return chars.length > TITLE_CHARS ? `${chars.slice(0, TITLE_CHARS).join('').trimEnd()}…` : line;
}

/** A file's name without its extension. */
export function baseName(name: string): string {
	return name.replace(/\.[^./\\]+$/, '');
}

export function isTimed(segments: readonly Segment[]): boolean {
	return segments.some((segment) => segment.start !== undefined);
}

/** "12 lines" for subtitles, "3 paragraphs" for prose. */
export function extent(segments: readonly Segment[]): string {
	const n = segments.length;
	return `${n} ${isTimed(segments) ? 'line' : 'paragraph'}${n === 1 ? '' : 's'}`;
}

/** `m:ss`, or `h:mm:ss` once it runs past an hour. */
export function clock(ms: number): string {
	const total = Math.round(ms / 1000);
	const seconds = `${total % 60}`.padStart(2, '0');
	const minutes = Math.floor(total / 60) % 60;
	const hours = Math.floor(total / 3600);
	return hours > 0
		? `${hours}:${`${minutes}`.padStart(2, '0')}:${seconds}`
		: `${minutes}:${seconds}`;
}

export type Tab = 'video' | 'text' | 'textbook' | 'write';

/**
 * The drawer a `?tab=` opens. No `tab`, or one nothing answers to, is a closed
 * drawer: the library is the page, and adding to it is something asked for.
 */
export function tabFrom(value: string | null): Tab | undefined {
	return value === 'video' || value === 'text' || value === 'textbook' || value === 'write'
		? value
		: undefined;
}

export type Show = 'all' | 'videos' | 'texts';

/** The library filter a `?show=` names; absent or unknown shows everything. */
export function showFrom(value: string | null): Show {
	return value === 'videos' || value === 'texts' ? value : 'all';
}

export type Sort = 'recent' | 'recommended' | 'easiest' | 'hardest';

/** The library sort a `?sort=` names; absent or unknown keeps newest-first. */
export function sortFrom(value: string | null): Sort {
	return value === 'recommended' || value === 'easiest' || value === 'hardest' ? value : 'recent';
}

/**
 * The library's URL with this drawer, filter and sort. All three are
 * independent facts, so every link that changes one carries the others through
 * unchanged, and defaults are left out rather than spelled.
 */
export function libraryHref(tab: Tab | undefined, show: Show, sort: Sort = 'recent'): string {
	const params = new URLSearchParams();
	if (tab) params.set('tab', tab);
	if (show !== 'all') params.set('show', show);
	if (sort !== 'recent') params.set('sort', sort);
	const query = params.toString();
	return query ? `/read?${query}` : '/read';
}

/** A video is a text with a recording behind it, a YouTube one or a file. */
export function isVideo(text: Pick<ReadingText, 'media'>): boolean {
	return (text.media?.length ?? 0) > 0;
}

/** The texts a filter shows, in the order they came. */
export function shown<T extends Pick<ReadingText, 'media'>>(texts: readonly T[], show: Show): T[] {
	if (show === 'all') return [...texts];
	return texts.filter((text) => isVideo(text) === (show === 'videos'));
}

/**
 * Orders `texts` according to `sort`, using comprehension `progress` for the
 * readiness/difficulty sorts and keeping the incoming order (`recent`) on ties.
 */
export function sortTexts<T extends Pick<ReadingText, 'id'>>(
	texts: readonly T[],
	progress: ReadonlyMap<string, TextProgress>,
	sort: Sort
): T[] {
	if (sort === 'recent') return [...texts];
	return texts
		.map((text, index) => ({ text, index, p: progress.get(text.id) }))
		.sort((a, b) => {
			if (sort === 'recommended') {
				const diff = recommendationScore(b.p) - recommendationScore(a.p);
				if (Math.abs(diff) > 1e-9) return diff;
			} else {
				const aHas = (a.p?.totalTokens ?? 0) > 0;
				const bHas = (b.p?.totalTokens ?? 0) > 0;
				if (aHas !== bHas) return aHas ? -1 : 1;
				if (aHas && bHas) {
					const aRatio = a.p!.knownRatio;
					const bRatio = b.p!.knownRatio;
					const diff = sort === 'easiest' ? bRatio - aRatio : aRatio - bRatio;
					if (Math.abs(diff) > 1e-9) return diff;
				}
			}
			return a.index - b.index;
		})
		.map(({ text }) => text);
}

export type SourceKind = 'youtube' | 'file' | 'imported' | 'generated';

/** Where a text came from, as the card's corner badge says it. */
export function sourceOf(text: Pick<ReadingText, 'media' | 'source'>): SourceKind {
	if (text.media?.some((m) => m.kind === 'youtube')) return 'youtube';
	if (isVideo(text)) return 'file';
	return text.source === 'generated' ? 'generated' : 'imported';
}

export const SOURCE_NAMES: Record<SourceKind, string> = {
	youtube: 'YouTube',
	file: 'Video file',
	imported: 'Imported',
	generated: 'Written'
};

/** How much of a text a card shows: a few lines in a small tile, faded out. */
export const EXCERPT_CHARS = 200;

/**
 * The opening of a text as one run, whitespace collapsed — a card shows a
 * glimpse of the page, not its paragraphs — cut at `limit` characters (code
 * points, so a CJK text is not cut mid-surrogate). No ellipsis: the tile
 * fades the end out.
 */
export function excerpt(segments: readonly Segment[], limit = EXCERPT_CHARS): string {
	const chars: string[] = [];
	for (const segment of segments) {
		const text = segment.text.replace(/\s+/g, ' ').trim();
		if (!text) continue;
		if (chars.length > 0) chars.push(' ');
		chars.push(...text);
		if (chars.length >= limit) break;
	}
	return chars.slice(0, limit).join('').trimEnd();
}

/**
 * How long a recording runs, read off its subtitles: the `end` of the last
 * timed segment, as `clock` writes it. Undefined for a text with no timings.
 */
export function duration(segments: readonly Segment[]): string | undefined {
	for (let i = segments.length - 1; i >= 0; i--) {
		const end = segments[i].end;
		if (end !== undefined) return clock(end);
	}
	return undefined;
}
