import { readKey, writeKey } from '$lib/storage';
import type { ReadingMedia } from '$lib/types';

export type FileMedia = Extract<ReadingMedia, { kind: 'file' }>;
export type RecordingKind = ReadingMedia['kind'];

export function youtubeOf(media: readonly ReadingMedia[] | undefined): string | undefined {
	const found = media?.find((m) => m.kind === 'youtube');
	return found?.kind === 'youtube' ? found.videoId : undefined;
}

export function fileOf(media: readonly ReadingMedia[] | undefined): FileMedia | undefined {
	const found = media?.find((m) => m.kind === 'file');
	return found?.kind === 'file' ? found : undefined;
}

export function fileMedia(file: Pick<File, 'name' | 'type'>): FileMedia {
	return { kind: 'file', name: file.name, ...(file.type ? { type: file.type } : {}) };
}

export function recordingsOf(
	youtube: string | undefined,
	file: FileMedia | undefined
): ReadingMedia[] {
	return [
		...(youtube ? [{ kind: 'youtube', videoId: youtube } as const] : []),
		...(file ? [file] : [])
	];
}

/** Which recording plays: the file only when there is one and the switch asks for it. */
export function playing(
	media: readonly ReadingMedia[] | undefined,
	preferFile: boolean
): RecordingKind | undefined {
	const youtube = youtubeOf(media) !== undefined;
	const file = fileOf(media) !== undefined;
	if (file && (preferFile || !youtube)) return 'file';
	return youtube ? 'youtube' : undefined;
}

const PLAY_FILE_KEY = 'll.playFromFile.';

export function prefersFile(textId: string): boolean {
	return readKey(PLAY_FILE_KEY + textId) === '1';
}

export function setPrefersFile(textId: string, on: boolean): void {
	writeKey(PLAY_FILE_KEY + textId, on ? '1' : undefined);
}
