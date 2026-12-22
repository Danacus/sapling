import { recommendationScore, type TextProgress } from '$lib/reading';
import type { ReadingText } from '$lib/types';

const TABS = ['video', 'text', 'textbook', 'write'] as const;
const SHOWS = ['all', 'videos', 'texts'] as const;
const SORTS = ['recent', 'recommended', 'easiest', 'hardest'] as const;

export type Tab = (typeof TABS)[number];
export type Show = (typeof SHOWS)[number];
export type Sort = (typeof SORTS)[number];

export interface LibraryView {
	tab?: Tab;
	show: Show;
	sort: Sort;
}

export function viewFrom(params: URLSearchParams): LibraryView {
	const named = <T extends string>(key: string, options: readonly T[]) =>
		options.find((option) => option === params.get(key));
	return {
		tab: named('tab', TABS),
		show: named('show', SHOWS) ?? 'all',
		sort: named('sort', SORTS) ?? 'recent'
	};
}

export function libraryHref({ tab, show, sort }: LibraryView): string {
	const params = new URLSearchParams();
	if (tab) params.set('tab', tab);
	if (show !== 'all') params.set('show', show);
	if (sort !== 'recent') params.set('sort', sort);
	return params.size > 0 ? `/read?${params}` : '/read';
}

/** A video is a text with a recording behind it, a YouTube one or a file. */
export function isVideo(text: Pick<ReadingText, 'media'>): boolean {
	return (text.media?.length ?? 0) > 0;
}

export function shown<T extends Pick<ReadingText, 'media'>>(texts: readonly T[], show: Show): T[] {
	return texts.filter((text) => show === 'all' || isVideo(text) === (show === 'videos'));
}

/** `texts` in the order `sort` names, ties as they came and texts with no words last. */
export function sortTexts<T extends Pick<ReadingText, 'id'>>(
	texts: readonly T[],
	progress: ReadonlyMap<string, TextProgress>,
	sort: Sort
): T[] {
	if (sort === 'recent') return [...texts];
	const score = ({ id }: T): number => {
		const found = progress.get(id);
		if (!found) return -2;
		if (sort === 'recommended') return recommendationScore(found);
		return sort === 'easiest' ? found.knownRatio : -found.knownRatio;
	};
	return [...texts].sort((a, b) => score(b) - score(a));
}
