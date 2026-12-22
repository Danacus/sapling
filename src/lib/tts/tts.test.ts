/** Which engine speaks and which player plays it, per host. */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { fakeStorage } from '$lib/storage.testing';

const sherpa = {
	initSherpa: vi.fn(async () => {}),
	synthesize: vi.fn(async () => new Blob(['browser']))
};

class NoAudioOutput extends Error {}

const NATIVE_STATUS = {
	model: 'kokoro-multi-lang-v1_1',
	installed: true,
	bytes: 426654376,
	downloadBytes: 364816464,
	loaded: false,
	playback: true
};

/** The Android build synthesizes but has no `tts_play` or `tts_stop`. */
const SYNTHESIS_ONLY_STATUS = { ...NATIVE_STATUS, playback: false };

const native = {
	installNative: vi.fn(async () => {}),
	synthesizeNatively: vi.fn(async () => new Blob(['native'])),
	nativeVoiceStatus: vi.fn(async () => NATIVE_STATUS),
	playOnHost: vi.fn(async (_clip: Blob) => {}),
	stopOnHost: vi.fn(() => {}),
	NoAudioOutput
};

const store = {
	readClip: vi.fn(async (): Promise<Blob | undefined> => undefined),
	writeClip: vi.fn(async () => {}),
	audioCaches: vi.fn(async () => []),
	clearAudioCache: vi.fn(async () => {})
};

vi.mock('./sherpa', () => sherpa);
vi.mock('./native', () => native);
vi.mock('./audio-store', () => store);

/** The one language both engines are supposed to speak. */
const MANDARIN = 'zh-CN';
/** `zf_001`, the default Mandarin speaker — see `languages.ts`. */
const ZF_001 = 3;

/** Every clip ends on the next microtask; `pause()` fires `onpause`, as a cut-off clip does. */
class FakeAudio {
	static built: FakeAudio[] = [];
	onended: (() => void) | null = null;
	onerror: (() => void) | null = null;
	onpause: (() => void) | null = null;
	paused = false;

	constructor(public readonly src: string) {
		FakeAudio.built.push(this);
	}

	play(): Promise<void> {
		queueMicrotask(() => {
			if (!this.paused) this.onended?.();
		});
		return Promise.resolve();
	}

	pause(): void {
		this.paused = true;
		this.onpause?.();
	}
}

function pretendTauri(): void {
	Object.defineProperty(globalThis, 'window', {
		value: { __TAURI_INTERNALS__: {} },
		configurable: true,
		writable: true
	});
}

async function loadTts(): Promise<typeof import('./tts')> {
	vi.resetModules();
	return import('./tts');
}

beforeEach(() => {
	vi.clearAllMocks();
	// `clearAllMocks` keeps implementations.
	native.playOnHost.mockReset();
	native.playOnHost.mockImplementation(async () => {});
	native.nativeVoiceStatus.mockReset();
	native.nativeVoiceStatus.mockImplementation(async () => NATIVE_STATUS);
	FakeAudio.built = [];
	Object.defineProperty(globalThis, 'Audio', {
		value: FakeAudio,
		configurable: true,
		writable: true
	});
});

afterEach(() => {
	// Leave node as node, or the next file inherits a fake window.
	Reflect.deleteProperty(globalThis, 'window');
	Reflect.deleteProperty(globalThis, 'Audio');
	vi.restoreAllMocks();
});

describe('choosing the host that speaks Kokoro', () => {
	it('selects the Cantonese VITS model instead of falling back', async () => {
		const { warmSpeech } = await loadTts();

		await warmSpeech('今日天氣真係好好', 'yue');

		expect(sherpa.synthesize).toHaveBeenCalledWith('cantonese', '今日天氣真係好好', 0, 1);
	});

	it('synthesizes through the browser worker when there is no Tauri host', async () => {
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);

		expect(sherpa.synthesize).toHaveBeenCalledWith('kokoro', '你好', ZF_001, 1);
		expect(native.synthesizeNatively).not.toHaveBeenCalled();
	});

	it('synthesizes through the native host inside Tauri', async () => {
		pretendTauri();
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);

		expect(native.synthesizeNatively).toHaveBeenCalledWith('kokoro', '你好', ZF_001, 1);
		expect(sherpa.synthesize).not.toHaveBeenCalled();
	});

	it('preloads through whichever host provides the model', async () => {
		const browser = await loadTts();
		await browser.preloadVoice(MANDARIN);
		expect(sherpa.initSherpa).toHaveBeenCalledTimes(1);
		expect(native.installNative).not.toHaveBeenCalled();

		pretendTauri();
		const desktop = await loadTts();
		await desktop.preloadVoice(MANDARIN);
		expect(native.installNative).toHaveBeenCalledTimes(1);
		expect(sherpa.initSherpa).toHaveBeenCalledTimes(1);
	});

	it('preloads the model selected by language', async () => {
		const { preloadVoice } = await loadTts();

		await preloadVoice('yue');

		expect(sherpa.initSherpa).toHaveBeenCalledWith('cantonese', undefined);
	});

	it('reports progress from the host that is downloading', async () => {
		pretendTauri();
		const { preloadVoice } = await loadTts();

		const onProgress = () => {};
		await preloadVoice(MANDARIN, onProgress);

		expect(native.installNative).toHaveBeenCalledWith('kokoro', onProgress);
	});

	it('reports each host’s own first-run download size', async () => {
		const browser = await loadTts();
		expect(await browser.voiceDownloadBytes()).toBe(11903250 + 426654376);
		expect(await browser.voiceDownloadBytes('yue')).toBe(11903250 + 114426339);

		pretendTauri();
		const desktop = await loadTts();
		expect(await desktop.voiceDownloadBytes()).toBe(364816464);
	});
});

describe('a Tauri host with no voice of its own', () => {
	/** A shell built without the `tts` feature: its commands are not registered. */
	function voicelessHost(): void {
		pretendTauri();
		native.nativeVoiceStatus.mockRejectedValue(new Error('Command tts_status not found'));
		vi.spyOn(console, 'warn').mockImplementation(() => {});
	}

	it('lets the browser voice speak instead of reaching for a command that is not there', async () => {
		voicelessHost();
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);
		await speak('再见', MANDARIN);

		expect(native.synthesizeNatively).not.toHaveBeenCalled();
		// Nothing was synthesized, so nothing was played — by the host or by an
		// element. `speakWithWebSpeech` is what actually says the word.
		expect(native.playOnHost).not.toHaveBeenCalled();
		expect(FakeAudio.built).toHaveLength(0);
	});

	it('asks once and remembers the answer', async () => {
		voicelessHost();
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);
		await warmSpeech('再见', MANDARIN);

		expect(native.nativeVoiceStatus).toHaveBeenCalledTimes(1);
	});

	it('reports nothing to download rather than rejecting into Settings', async () => {
		voicelessHost();
		const { voiceDownloadBytes } = await loadTts();

		// Settings fires this off unawaited, so a rejection would be an unhandled
		// one on a screen the learner is already looking at.
		await expect(voiceDownloadBytes()).resolves.toBe(0);
	});

	it('fails an explicit preload with a reason, and never starts a download', async () => {
		voicelessHost();
		const { preloadVoice } = await loadTts();

		await expect(preloadVoice(MANDARIN)).rejects.toThrow('no built-in voice');
		expect(native.installNative).not.toHaveBeenCalled();
	});
});

describe('a Tauri host that synthesizes but does not play', () => {
	function synthesisOnlyHost(): void {
		pretendTauri();
		native.nativeVoiceStatus.mockResolvedValue(SYNTHESIS_ONLY_STATUS);
	}

	it('still synthesizes on the host', async () => {
		synthesisOnlyHost();
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);

		expect(native.synthesizeNatively).toHaveBeenCalledWith('kokoro', '你好', ZF_001, 1);
		expect(sherpa.synthesize).not.toHaveBeenCalled();
	});

	it('plays every clip in the webview, and never asks the host to', async () => {
		synthesisOnlyHost();
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);
		await speak('再见', MANDARIN);

		expect(native.playOnHost).not.toHaveBeenCalled();
		expect(FakeAudio.built).toHaveLength(2);
		expect(warn).not.toHaveBeenCalled();
	});

	it('stops an element clip rather than reaching for tts_stop', async () => {
		synthesisOnlyHost();
		const { speak, stopSpeaking } = await loadTts();

		await speak('你好', MANDARIN);
		stopSpeaking();

		expect(native.stopOnHost).not.toHaveBeenCalled();
	});

	it('asks once, like every other host question', async () => {
		synthesisOnlyHost();
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);
		await speak('再见', MANDARIN);

		expect(native.nativeVoiceStatus).toHaveBeenCalledTimes(1);
	});
});

describe('the stored clip cache', () => {
	it('is read and written in a browser', async () => {
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);

		expect(store.readClip).toHaveBeenCalledTimes(1);
		expect(store.writeClip).toHaveBeenCalledTimes(1);
	});

	it('is skipped on the desktop, where re-synthesis is cheaper', async () => {
		pretendTauri();
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);

		expect(store.readClip).not.toHaveBeenCalled();
		expect(store.writeClip).not.toHaveBeenCalled();
	});

	it('still dedupes replays in memory on the desktop', async () => {
		pretendTauri();
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);
		await warmSpeech('你好', MANDARIN);

		expect(native.synthesizeNatively).toHaveBeenCalledTimes(1);
	});
});

describe('choosing the player', () => {
	it('builds an audio element in a browser', async () => {
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);

		expect(FakeAudio.built).toHaveLength(1);
		expect(native.playOnHost).not.toHaveBeenCalled();
	});

	it('plays through the host inside Tauri, and builds no element at all', async () => {
		pretendTauri();
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);

		expect(native.playOnHost).toHaveBeenCalledTimes(1);
		// The whole point: WebKitGTK's element path is a second of latency per
		// clip, so nothing may quietly build one alongside the host call.
		expect(FakeAudio.built).toHaveLength(0);
	});

	it('sends the host the clip that was synthesized', async () => {
		pretendTauri();
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);

		const [clip] = native.playOnHost.mock.calls[0];
		expect(await clip.text()).toBe('native');
	});

	it('resolves only once the host says the clip has finished', async () => {
		pretendTauri();
		let finish = (): void => {};
		native.playOnHost.mockImplementationOnce(
			() =>
				new Promise<void>((resolve) => {
					finish = resolve;
				})
		);
		const { speak } = await loadTts();

		let spoken = false;
		const speaking = speak('你好', MANDARIN).then(() => {
			spoken = true;
		});
		await vi.waitFor(() => expect(native.playOnHost).toHaveBeenCalledTimes(1));
		expect(spoken).toBe(false);

		finish();
		await speaking;
		expect(spoken).toBe(true);
	});
});

describe('when the host cannot play', () => {
	it('falls back to the element path and warns once, not once per word', async () => {
		pretendTauri();
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
		native.playOnHost.mockRejectedValue(new NoAudioOutput('no audio output device: none found'));
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);
		await speak('再见', MANDARIN);

		// Latched: the second word never asks the host again.
		expect(native.playOnHost).toHaveBeenCalledTimes(1);
		expect(FakeAudio.built).toHaveLength(2);
		expect(warn).toHaveBeenCalledTimes(1);
	});

	it('treats a refused clip as one clip, and keeps asking the host', async () => {
		pretendTauri();
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
		native.playOnHost.mockRejectedValueOnce(new Error('that clip is not a WAV file'));
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);
		await speak('再见', MANDARIN);

		expect(native.playOnHost).toHaveBeenCalledTimes(2);
		// One element for the refused clip, none for the one that played.
		expect(FakeAudio.built).toHaveLength(1);
		expect(warn).toHaveBeenCalledTimes(1);
	});
});

describe('cutting off what is playing', () => {
	it('stops the host clip when a second phrase is spoken', async () => {
		pretendTauri();
		native.playOnHost.mockImplementationOnce(() => new Promise<void>(() => {}));
		const { speak } = await loadTts();

		void speak('你好', MANDARIN);
		// Let the first clip reach the host before the second one starts.
		await vi.waitFor(() => expect(native.playOnHost).toHaveBeenCalledTimes(1));
		await speak('再见', MANDARIN);

		expect(native.stopOnHost).toHaveBeenCalledTimes(1);
		expect(native.playOnHost).toHaveBeenCalledTimes(2);
	});

	it('stops the host clip on an explicit stopSpeaking', async () => {
		pretendTauri();
		native.playOnHost.mockImplementationOnce(() => new Promise<void>(() => {}));
		const { speak, stopSpeaking } = await loadTts();

		void speak('你好', MANDARIN);
		await vi.waitFor(() => expect(native.playOnHost).toHaveBeenCalledTimes(1));
		stopSpeaking();

		expect(native.stopOnHost).toHaveBeenCalledTimes(1);
	});

	it('never reaches for the host in a browser', async () => {
		const { speak, stopSpeaking } = await loadTts();

		await speak('你好', MANDARIN);
		stopSpeaking();

		expect(native.stopOnHost).not.toHaveBeenCalled();
		expect(FakeAudio.built[0].paused).toBe(false);
	});
});

describe('the hosted voice', () => {
	const VOXTRAL_CACHE = 'll-tts-audio:mistralai/voxtral-mini-tts-3-1';
	const fetchMock = vi.fn(
		async () => new Response('mp3', { headers: { 'Content-Type': 'audio/mpeg' } })
	);

	beforeEach(() => {
		vi.stubGlobal('localStorage', fakeStorage());
		vi.stubGlobal('fetch', fetchMock);
		localStorage.setItem('ll.ttsEngine', 'online');
		localStorage.setItem('ll.openrouter.apiKey', 'sk-test');
	});

	afterEach(() => vi.unstubAllGlobals());

	it('keeps its clips in the cache of its model, on a native host too', async () => {
		pretendTauri();
		const { warmSpeech } = await loadTts();

		await warmSpeech('你好', MANDARIN);

		expect(native.synthesizeNatively).not.toHaveBeenCalled();
		expect(store.writeClip).toHaveBeenCalledWith(
			VOXTRAL_CACHE,
			expect.stringContaining('voice_3142'),
			expect.any(Blob)
		);
	});

	it('pays for nothing it has stored', async () => {
		store.readClip.mockResolvedValueOnce(new Blob(['stored']));
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);

		expect(fetchMock).not.toHaveBeenCalled();
		expect(FakeAudio.built).toHaveLength(1);
	});

	it('leaves a language without a voice to the browser', async () => {
		const { speak } = await loadTts();

		await speak('今日', 'yue');

		expect(fetchMock).not.toHaveBeenCalled();
		expect(FakeAudio.built).toHaveLength(0);
	});

	it('resolves when the request fails, and stores nothing', async () => {
		vi.spyOn(console, 'warn').mockImplementation(() => {});
		fetchMock.mockRejectedValueOnce(new TypeError('offline'));
		const { speak } = await loadTts();

		await speak('你好', MANDARIN);

		expect(store.writeClip).not.toHaveBeenCalled();
		expect(FakeAudio.built).toHaveLength(0);
	});

	it('lets the downloaded voice stand in on a host with no browser voice, and says why', async () => {
		pretendTauri();
		vi.spyOn(console, 'warn').mockImplementation(() => {});
		fetchMock.mockResolvedValueOnce(new Response('no credits', { status: 402 }));
		const { speak, speechFailure } = await loadTts();

		await speak('你好', MANDARIN);

		expect(native.synthesizeNatively).toHaveBeenCalledWith('kokoro', '你好', ZF_001, 1);
		expect(native.playOnHost).toHaveBeenCalledTimes(1);
		expect(speechFailure()).toContain('402');

		await speak('再见', MANDARIN);
		expect(speechFailure()).toBeUndefined();
	});

	it('gives Cantonese to the downloaded voice on such a host', async () => {
		pretendTauri();
		const { speak, ttsAvailable } = await loadTts();

		expect(ttsAvailable('yue')).toBe(true);
		await speak('今日', 'yue');

		expect(fetchMock).not.toHaveBeenCalled();
		expect(native.synthesizeNatively).toHaveBeenCalledWith('cantonese', '今日', 0, 1);
	});

	it('says so when nothing at all can speak', async () => {
		pretendTauri();
		const { speak, speechFailure } = await loadTts();

		await speak('habari', 'sw');

		expect(speechFailure()).toContain('No voice');
	});

	it('does not play a clip that arrives after the learner moved on', async () => {
		let arrive = (_: Response): void => {};
		fetchMock.mockImplementationOnce(() => new Promise((resolve) => (arrive = resolve)));
		const { speak, stopSpeaking } = await loadTts();

		const speaking = speak('你好', MANDARIN);
		await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
		stopSpeaking();
		arrive(new Response('mp3', { headers: { 'Content-Type': 'audio/mpeg' } }));
		await speaking;

		expect(FakeAudio.built).toHaveLength(0);
		// Paid for, so kept.
		expect(store.writeClip).toHaveBeenCalledTimes(1);
	});
});
