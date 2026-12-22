import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { setApiKey, setBaseUrl } from '$lib/db/settings';
import { fakeStorage } from '$lib/storage.testing';

import {
	ONLINE_MODEL,
	onlineSpeechReady,
	onlineVoiceFor,
	onlineVoicesFor,
	setOnlineVoice,
	synthesizeOnline
} from './online';

const fetchMock = vi.fn<typeof fetch>();

beforeEach(() => {
	vi.stubGlobal('localStorage', fakeStorage());
	vi.stubGlobal('fetch', fetchMock);
	fetchMock.mockReset();
});

afterEach(() => {
	vi.unstubAllGlobals();
});

function audio(body = 'mp3', type = 'audio/mpeg'): Response {
	return new Response(body, { headers: { 'Content-Type': type } });
}

describe('choosing a voice', () => {
	it('gives a language only voices that speak it', () => {
		expect(onlineVoiceFor('zh-CN')?.label).toContain('Mei');
		expect(onlineVoiceFor('nb')?.tag).toBe('no');
		expect(onlineVoicesFor('fr').every((voice) => voice.tag === 'fr')).toBe(true);
	});

	it('gives an uncovered language no voice, never another language’s', () => {
		for (const tag of ['yue', 'zh-HK', 'sw', '', undefined]) {
			expect(onlineVoiceFor(tag)).toBeUndefined();
		}
	});

	it('prefers the region asked for', () => {
		expect(onlineVoiceFor('en')?.tag).toBe('en-US');
		expect(onlineVoiceFor('en-GB')?.tag).toBe('en-GB');
		expect(onlineVoicesFor('en-GB').some((voice) => voice.tag === 'en-US')).toBe(true);
	});

	it('remembers one choice per language and ignores a foreign one', () => {
		const himanshu = onlineVoicesFor('hi')[1];
		setOnlineVoice('hi', himanshu.id);
		setOnlineVoice('fr', himanshu.id);

		expect(onlineVoiceFor('hi')).toBe(himanshu);
		expect(onlineVoiceFor('fr')?.tag).toBe('fr');
	});
});

describe('the key', () => {
	it('is needed, and a key for another endpoint is never sent to OpenRouter', async () => {
		expect(onlineSpeechReady()).toBe(false);
		setApiKey('sk-test');
		expect(onlineSpeechReady()).toBe(true);

		setBaseUrl('https://llm.example/v1');
		expect(onlineSpeechReady()).toBe(false);
		await expect(synthesizeOnline(ONLINE_MODEL.voices[0], 'hi')).rejects.toThrow('key');
		expect(fetchMock).not.toHaveBeenCalled();
	});
});

describe('synthesizing', () => {
	const mei = onlineVoicesFor('zh')[0];

	beforeEach(() => setApiKey('sk-test'));

	it('asks for the text in the chosen voice', async () => {
		fetchMock.mockResolvedValue(audio());

		const clip = await synthesizeOnline(mei, '你好');

		const [url, init] = fetchMock.mock.calls[0];
		expect(url).toBe('https://openrouter.ai/api/v1/audio/speech');
		expect(new Headers(init?.headers).get('Authorization')).toBe('Bearer sk-test');
		expect(JSON.parse(String(init?.body))).toEqual({
			model: 'mistralai/voxtral-mini-tts-3-1',
			input: '你好',
			voice: 'voice_3142',
			response_format: 'mp3'
		});
		expect(clip.type).toBe('audio/mpeg');
		expect(await clip.text()).toBe('mp3');
	});

	it('rejects whatever is not a clip, so it is never cached', async () => {
		fetchMock.mockResolvedValueOnce(new Response('no credits', { status: 402 }));
		await expect(synthesizeOnline(mei, '你好')).rejects.toThrow('402');

		fetchMock.mockResolvedValueOnce(audio('{}', 'application/json'));
		await expect(synthesizeOnline(mei, '你好')).rejects.toThrow('not audio');

		fetchMock.mockResolvedValueOnce(audio(''));
		await expect(synthesizeOnline(mei, '你好')).rejects.toThrow('not audio');
	});
});
