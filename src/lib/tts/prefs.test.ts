import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { fakeStorage } from '$lib/storage.testing';

import { getTtsEngine, getTtsVoice, setTtsEngine, setTtsVoice } from './prefs';

beforeEach(() => {
	vi.stubGlobal('localStorage', fakeStorage());
});

afterEach(() => {
	vi.unstubAllGlobals();
});

describe('tts engine preference', () => {
	it('defaults to kokoro when nothing has been chosen', () => {
		expect(getTtsEngine()).toBe('kokoro');
	});

	it('round-trips every valid engine', () => {
		for (const engine of ['webspeech', 'off', 'online', 'kokoro'] as const) {
			setTtsEngine(engine);
			expect(getTtsEngine()).toBe(engine);
		}
	});

	it('reads a corrupted value as the default instead of returning junk', () => {
		localStorage.setItem('ll.ttsEngine', 'sqlite');
		expect(getTtsEngine()).toBe('kokoro');
	});

	it('refuses to store an unknown engine', () => {
		setTtsEngine('webspeech');
		setTtsEngine('nonsense' as never);
		expect(getTtsEngine()).toBe('webspeech');
	});

	it('falls back to the default with no storage at all', () => {
		vi.unstubAllGlobals();
		expect(getTtsEngine()).toBe('kokoro');
		expect(() => setTtsEngine('off')).not.toThrow();
	});
});

describe('tts voice preference', () => {
	it('defaults to auto, meaning "let the language mapping choose"', () => {
		expect(getTtsVoice()).toBe('auto');
	});

	it('round-trips every curated Mandarin voice', () => {
		for (const voice of ['zf_001', 'zf_018', 'zm_010', 'auto'] as const) {
			setTtsVoice(voice);
			expect(getTtsVoice()).toBe(voice);
		}
	});

	it('reads a corrupted or retired voice as the default', () => {
		localStorage.setItem('ll.ttsVoice', 'af_heart');
		expect(getTtsVoice()).toBe('auto');
	});

	it('refuses to store an unknown voice', () => {
		setTtsVoice('zm_010');
		setTtsVoice('zz_999' as never);
		expect(getTtsVoice()).toBe('zm_010');
	});

	it('falls back to the default with no storage at all', () => {
		vi.unstubAllGlobals();
		expect(getTtsVoice()).toBe('auto');
		expect(() => setTtsVoice('zf_018')).not.toThrow();
	});
});
