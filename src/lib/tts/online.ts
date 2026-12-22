/**
 * Speech from a hosted model: OpenRouter's `POST /audio/speech`, billed per character. Another
 * model is another `OnlineModel`; its clips get a cache of their own (`models.ts`).
 */

import { getApiKey, getBaseUrl } from '$lib/db/settings';
import { isMockForced } from '$lib/llm/mock';
import { OPENROUTER_BASE_URL } from '$lib/llm/models';
import { isOpenRouterEndpoint } from '$lib/llm/openrouter-auth';
import { readKey, writeKey } from '$lib/storage';
import { primarySubtag } from '$lib/text';

import { regionOf } from './languages';

export interface OnlineVoice {
	readonly id: string;
	readonly label: string;
	/** Fixed by the voice: a request has no language field. */
	readonly tag: string;
}

interface OnlineModel {
	readonly id: string;
	readonly label: string;
	/** The first voice of a language is its default. */
	readonly voices: readonly OnlineVoice[];
}

/**
 * Mistral's table (docs.mistral.ai/studio/audio/text-to-speech/voices), less the voices
 * OpenRouter does not list: Cantonese and Flemish among them.
 */
const VOXTRAL: OnlineModel = {
	id: 'mistralai/voxtral-mini-tts-3-1',
	label: 'Voxtral Mini TTS 3.1',
	voices: [
		{ id: 'voice_478', label: 'Sheila (American, female)', tag: 'en-US' },
		{ id: 'voice_447', label: 'Margaret (American, female)', tag: 'en-US' },
		{ id: 'voice_485', label: 'Rob (American, male)', tag: 'en-US' },
		{ id: 'voice_3150', label: 'James (American, male)', tag: 'en-US' },
		{ id: 'voice_1787', label: 'Mary (British, female)', tag: 'en-GB' },
		{ id: 'voice_1786', label: 'Sky (British, female)', tag: 'en-GB' },
		{ id: 'voice_590', label: 'Harriet (British, female)', tag: 'en-GB' },
		{ id: 'voice_1788', label: 'David (British, male)', tag: 'en-GB' },
		{ id: 'voice_591', label: 'Fred (British, male)', tag: 'en-GB' },
		{ id: 'voice_3149', label: 'Hugo (British, male)', tag: 'en-GB' },
		{ id: 'voice_3147', label: 'Howard (British, male)', tag: 'en-GB' },
		{ id: 'voice_592', label: 'Marie (female)', tag: 'fr' },
		{ id: 'voice_3137', label: 'Manon (female)', tag: 'fr' },
		{ id: 'voice_589', label: 'Lea (female)', tag: 'fr' },
		{ id: 'voice_3141', label: 'Camille (female)', tag: 'fr' },
		{ id: 'voice_483', label: 'Elena (female)', tag: 'es' },
		{ id: 'voice_481', label: 'Heidi (female)', tag: 'de' },
		{ id: 'voice_482', label: 'Lorenzo (male)', tag: 'it' },
		{ id: 'voice_480', label: 'Gabriela (female)', tag: 'pt' },
		{ id: 'voice_479', label: 'Maryam (female)', tag: 'ar' },
		{ id: 'voice_3143', label: 'Jordi (male)', tag: 'ca' },
		{ id: 'voice_3139', label: 'Ananya (female)', tag: 'hi' },
		{ id: 'voice_3153', label: 'Himanshu (male)', tag: 'hi' },
		{ id: 'voice_3146', label: 'Olivia (female)', tag: 'hu' },
		{ id: 'voice_3133', label: 'Haruto (male)', tag: 'ja' },
		{ id: 'voice_3136', label: 'Sung (male)', tag: 'ko' },
		{ id: 'voice_3135', label: 'Jin (male)', tag: 'ko' },
		{ id: 'voice_3145', label: 'Lotte (female)', tag: 'nl' },
		{ id: 'voice_3134', label: 'Lars (male)', tag: 'no' },
		{ id: 'voice_3154', label: 'Leon (male)', tag: 'pl' },
		{ id: 'voice_3155', label: 'Irina (female)', tag: 'ro' },
		{ id: 'voice_3132', label: 'Tatiana (female)', tag: 'ru' },
		{ id: 'voice_3138', label: 'Oran (male)', tag: 'tr' },
		{ id: 'voice_3140', label: 'Taras (male)', tag: 'uk' },
		{ id: 'voice_3144', label: 'Huong (female)', tag: 'vi' },
		{ id: 'voice_3142', label: 'Mei (female)', tag: 'zh' }
	]
};

export const ONLINE_MODEL = VOXTRAL;

/** Past this the browser voice speaks instead: a lesson does not wait on a dead connection. */
const TIMEOUT_MS = 15_000;

function voiceLanguage(tag: string | undefined): string | undefined {
	const language = primarySubtag(tag);
	if (language === 'nb' || language === 'nn') return 'no';
	// Tagged `zh`, but read aloud in Cantonese.
	if (language === 'zh' && ['HK', 'MO'].includes(regionOf(tag) ?? '')) return undefined;
	return language;
}

/** The voices that speak a language, those of its own region first. */
export function onlineVoicesFor(tag: string | undefined): readonly OnlineVoice[] {
	const language = voiceLanguage(tag);
	if (!language) return [];
	const region = regionOf(tag);
	const local = (voice: OnlineVoice) => Number(!!region && regionOf(voice.tag) === region);
	return ONLINE_MODEL.voices
		.filter((voice) => primarySubtag(voice.tag) === language)
		.sort((a, b) => local(b) - local(a));
}

const voiceKey = (tag: string | undefined) => `ll.ttsOnlineVoice.${voiceLanguage(tag)}`;

/** The learner's voice for a language, else its default; `undefined` when none speaks it. */
export function onlineVoiceFor(tag: string | undefined): OnlineVoice | undefined {
	const voices = onlineVoicesFor(tag);
	const chosen = readKey(voiceKey(tag));
	return voices.find((voice) => voice.id === chosen) ?? voices[0];
}

export function setOnlineVoice(tag: string | undefined, id: string): void {
	if (onlineVoicesFor(tag).some((voice) => voice.id === id)) writeKey(voiceKey(tag), id);
}

/** The key, unless it belongs to another endpoint or the mock is forced. */
function speechKey(): string | undefined {
	return isOpenRouterEndpoint(getBaseUrl()) && !isMockForced() ? getApiKey() : undefined;
}

export function onlineSpeechReady(): boolean {
	return speechKey() !== undefined;
}

export async function synthesizeOnline(voice: OnlineVoice, text: string): Promise<Blob> {
	const key = speechKey();
	if (!key) throw new Error('online speech needs an OpenRouter key');
	const response = await fetch(`${OPENROUTER_BASE_URL}/audio/speech`, {
		method: 'POST',
		headers: { Authorization: `Bearer ${key}`, 'Content-Type': 'application/json' },
		body: JSON.stringify({
			model: ONLINE_MODEL.id,
			input: text,
			voice: voice.id,
			response_format: 'mp3'
		}),
		signal: AbortSignal.timeout(TIMEOUT_MS)
	});
	if (!response.ok) {
		const detail = await response.text().catch(() => '');
		throw new Error(`speech request failed: HTTP ${response.status} ${detail.slice(0, 200)}`);
	}
	const bytes = await response.arrayBuffer();
	// Whatever is returned here is cached, so an error page must not pass for a clip.
	const type = response.headers.get('Content-Type') ?? '';
	if (!type.startsWith('audio/') || bytes.byteLength === 0) {
		throw new Error(`the speech reply is not audio: ${type || 'no type'}`);
	}
	return new Blob([bytes], { type: 'audio/mpeg' });
}
