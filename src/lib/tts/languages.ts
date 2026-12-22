/**
 * Which engine and speaker can honestly pronounce a language. Kokoro v1.1-zh covers Mandarin
 * and English and Cantonese has its own model; the rest use Web Speech.
 * The hosted model's voices are in `online.ts`.
 */

import { primarySubtag } from '$lib/text';

import { getTtsVoice, type TtsVoice } from './prefs';
import type { TtsModelId } from './models';

/** Ids are positions in `voices.bin`, fixed by k2-fsa's `generate_voices_bin.py`. */
interface KokoroSpeaker {
	readonly name: string;
	readonly id: number;
	readonly label: string;
}

export interface SherpaVoice extends KokoroSpeaker {
	readonly model: TtsModelId;
}

const AF_MAPLE: KokoroSpeaker = { name: 'af_maple', id: 0, label: 'English — Maple (American)' };
const BF_VALE: KokoroSpeaker = { name: 'bf_vale', id: 2, label: 'English — Vale (British)' };

/** Three of a hundred. `zf_001` is upstream's own reference voice. */
export const MANDARIN_SPEAKERS: readonly KokoroSpeaker[] = [
	{ name: 'zf_001', id: 3, label: 'Mandarin — female (zf_001)' },
	{ name: 'zf_018', id: 12, label: 'Mandarin — female (zf_018)' },
	{ name: 'zm_010', id: 59, label: 'Mandarin — male (zm_010)' }
];

export const DEFAULT_MANDARIN_SPEAKER = MANDARIN_SPEAKERS[0];

/**
 * The Kokoro speaker for a language, or `undefined`. `voice` applies to Mandarin only: English
 * always uses its own.
 */
export function kokoroSpeakerFor(
	tag: string | undefined,
	voice: TtsVoice = getTtsVoice()
): KokoroSpeaker | undefined {
	if (primarySubtag(tag) === 'en') return regionOf(tag) === 'GB' ? BF_VALE : AF_MAPLE;
	if (!isMandarin(tag)) return undefined;

	return MANDARIN_SPEAKERS.find((speaker) => speaker.name === voice) ?? DEFAULT_MANDARIN_SPEAKER;
}

/** Simplified Chinese once CLDR fills in the script: not `zh-TW`, `zh-HK` or `yue`. */
export function isMandarin(tag: string | undefined): boolean {
	const locale = localeOf(tag)?.maximize();
	return locale?.language === 'zh' && locale.script === 'Hans';
}

function localeOf(tag: string | undefined): Intl.Locale | undefined {
	if (!tag) return undefined;
	try {
		return new Intl.Locale(tag);
	} catch {
		return undefined;
	}
}

export function regionOf(tag: string | undefined): string | undefined {
	return localeOf(tag)?.region;
}

export function sherpaVoiceFor(
	tag: string | undefined,
	voice: TtsVoice = getTtsVoice()
): SherpaVoice | undefined {
	if (primarySubtag(tag) === 'yue') {
		return { model: 'cantonese', name: 'cantonese-xiaomaiiwn', id: 0, label: 'Cantonese' };
	}
	const speaker = kokoroSpeakerFor(tag, voice);
	return speaker ? { model: 'kokoro', ...speaker } : undefined;
}

export function sherpaSupports(tag: string | undefined): boolean {
	return sherpaVoiceFor(tag, 'auto') !== undefined;
}
