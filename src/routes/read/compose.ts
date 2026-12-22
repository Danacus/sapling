import type { ReadingText, Segment, SubtitleFormat } from '$lib/types';

import { isVideo } from './library';

/** A default title is a shelf label, and a first line can be a whole paragraph. */
export const TITLE_CHARS = 60;

export const FORMAT_NAMES: Record<SubtitleFormat, string> = {
	srt: 'SRT subtitles',
	vtt: 'WebVTT subtitles',
	'youtube-transcript': 'YouTube transcript',
	json3: 'YouTube captions'
};

export function firstLine(segments: readonly Segment[]): string {
	const lines = (segments[0]?.text ?? '').split('\n').map((line) => line.trim());
	const chars = [...(lines.find(Boolean) ?? '')];
	if (chars.length <= TITLE_CHARS) return chars.join('');
	return `${chars.slice(0, TITLE_CHARS).join('').trimEnd()}…`;
}

export function baseName(name: string): string {
	return name.replace(/\.[^./\\]+$/, '');
}

export function isTimed(segments: readonly Segment[]): boolean {
	return segments.some((segment) => segment.start !== undefined);
}

export function extent(segments: readonly Segment[]): string {
	const n = segments.length;
	return `${n} ${isTimed(segments) ? 'line' : 'paragraph'}${n === 1 ? '' : 's'}`;
}

export function clock(ms: number): string {
	const total = Math.round(ms / 1000);
	const two = (n: number) => `${n}`.padStart(2, '0');
	const hours = Math.floor(total / 3600);
	const minutes = Math.floor(total / 60) % 60;
	const seconds = two(total % 60);
	return hours > 0 ? `${hours}:${two(minutes)}:${seconds}` : `${minutes}:${seconds}`;
}

type SourceKind = 'youtube' | 'file' | 'imported' | 'generated';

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

export const EXCERPT_CHARS = 200;

/** The opening of a text as one run, cut at `limit` code points; the tile fades the end out. */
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

export function duration(segments: readonly Segment[]): string | undefined {
	const end = segments.findLast((segment) => segment.end !== undefined)?.end;
	return end === undefined ? undefined : clock(end);
}
