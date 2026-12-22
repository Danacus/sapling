import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const native = {
	nativeAsrStatus: vi.fn(async () => NATIVE_STATUS),
	dictateNatively: vi.fn((_handlers: unknown) => ({ stop: vi.fn(), abort: vi.fn() })),
	installAsrModel: vi.fn(async (_onProgress?: unknown) => {})
};

vi.mock('./native', () => native);

const NATIVE_STATUS = {
	model: 'sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2024-07-17',
	installed: true,
	bytes: 240_506_435,
	downloadBytes: 163_002_883,
	loaded: false,
	languages: ['zh', 'en', 'ja', 'ko', 'yue']
};

const NOT_DOWNLOADED = { ...NATIVE_STATUS, installed: false, bytes: 0 };

class FakeRecognition {
	static built = 0;
	lang = '';
	continuous = false;
	interimResults = false;
	maxAlternatives = 0;
	onresult: unknown = null;
	onerror: unknown = null;
	onend: (() => void) | null = null;

	constructor() {
		FakeRecognition.built += 1;
	}

	start(): void {}
	stop(): void {}
	abort(): void {}
}

function pretendTauri(): void {
	Object.defineProperty(globalThis, 'window', {
		value: { __TAURI_INTERNALS__: {} },
		configurable: true,
		writable: true
	});
}

/** A browser that has the Web Speech API. Chrome; never WebKitGTK or Firefox. */
function pretendWebSpeech(): void {
	Object.defineProperty(globalThis, 'SpeechRecognition', {
		value: FakeRecognition,
		configurable: true,
		writable: true
	});
}

async function loadAsr(): Promise<typeof import('./index')> {
	vi.resetModules();
	return import('./index');
}

const handlers = { onTranscript: vi.fn(), onEnd: vi.fn() };

beforeEach(() => {
	vi.clearAllMocks();
	native.nativeAsrStatus.mockReset();
	native.nativeAsrStatus.mockImplementation(async () => NATIVE_STATUS);
	FakeRecognition.built = 0;
});

afterEach(() => {
	// Leave node as node, or the next file inherits a fake window.
	Reflect.deleteProperty(globalThis, 'window');
	Reflect.deleteProperty(globalThis, 'SpeechRecognition');
	vi.restoreAllMocks();
});

describe('a browser', () => {
	it('never asks a host that is not there', async () => {
		pretendWebSpeech();
		const { dictationAvailable } = await loadAsr();

		await expect(dictationAvailable('zh-CN')).resolves.toBe(true);
		expect(native.nativeAsrStatus).not.toHaveBeenCalled();
	});

	it('dictates through Web Speech, in every language it has one for', async () => {
		pretendWebSpeech();
		const { dictationAvailable, listen } = await loadAsr();
		await dictationAvailable('zh-CN');

		expect(listen('zh-CN', handlers)).toBeDefined();
		expect(FakeRecognition.built).toBe(1);
		expect(native.dictateNatively).not.toHaveBeenCalled();
	});

	it('offers nothing for an unresolved language, rather than guessing one', async () => {
		pretendWebSpeech();
		const { dictationAvailable, listen } = await loadAsr();

		await expect(dictationAvailable(undefined)).resolves.toBe(false);
		expect(listen(undefined, handlers)).toBeUndefined();
		expect(FakeRecognition.built).toBe(0);
	});

	it('offers nothing where the browser has no recognizer — Firefox', async () => {
		const { dictationAvailable, listen } = await loadAsr();

		await expect(dictationAvailable('zh-CN')).resolves.toBe(false);
		expect(listen('zh-CN', handlers)).toBeUndefined();
	});

	it('has nothing to download', async () => {
		const { dictationDownloadBytes, dictationModelInstalled } = await loadAsr();

		await expect(dictationDownloadBytes()).resolves.toBe(0);
		await expect(dictationModelInstalled()).resolves.toBe(false);
	});
});

describe('a Tauri host with the model downloaded', () => {
	it('dictates natively in a language the model covers', async () => {
		pretendTauri();
		const { dictationAvailable, listen } = await loadAsr();

		await expect(dictationAvailable('zh-CN')).resolves.toBe(true);
		expect(listen('zh-CN', handlers)).toBeDefined();
		expect(native.dictateNatively).toHaveBeenCalledTimes(1);
	});

	it('matches on the primary subtag, so a script or a region still counts', async () => {
		pretendTauri();
		const { dictationAvailable } = await loadAsr();

		// `zh-CN`, `zh-Hans` and `zh-TW` all resolve to a `zh` the model reads.
		await expect(dictationAvailable('zh')).resolves.toBe(true);
		await expect(dictationAvailable('zh-Hans')).resolves.toBe(true);
		await expect(dictationAvailable('zh-TW')).resolves.toBe(true);
		await expect(dictationAvailable('ja')).resolves.toBe(true);
		await expect(dictationAvailable('ko')).resolves.toBe(true);
	});

	it('treats Cantonese as its own language, the way the voice does', async () => {
		pretendTauri();
		native.nativeAsrStatus.mockResolvedValue({ ...NATIVE_STATUS, languages: ['zh', 'en'] });
		const { dictationAvailable } = await loadAsr();

		// `yue` is in the model's list or it is not; it is never a kind of `zh`.
		await expect(dictationAvailable('yue')).resolves.toBe(false);
		await expect(dictationAvailable('zh-CN')).resolves.toBe(true);
	});

	it('offers nothing for a language the model does not cover', async () => {
		pretendTauri();
		const { dictationAvailable, listen } = await loadAsr();

		// No Web Speech in either Tauri webview, so this is genuinely no button.
		await expect(dictationAvailable('nl')).resolves.toBe(false);
		expect(listen('nl', handlers)).toBeUndefined();
		expect(native.dictateNatively).not.toHaveBeenCalled();
	});

	it('says what a covered language costs and that it is already here', async () => {
		pretendTauri();
		const { dictationDownloadBytes, dictationModelInstalled, dictationCoversLanguage } =
			await loadAsr();

		await expect(dictationDownloadBytes()).resolves.toBe(163_002_883);
		await expect(dictationModelInstalled()).resolves.toBe(true);
		await expect(dictationCoversLanguage('ja')).resolves.toBe(true);
		await expect(dictationCoversLanguage('nl')).resolves.toBe(false);
	});

	it('asks once and remembers the answer', async () => {
		pretendTauri();
		const { dictationAvailable, dictationDownloadBytes } = await loadAsr();

		await dictationAvailable('zh-CN');
		await dictationAvailable('ja');
		await dictationDownloadBytes();

		expect(native.nativeAsrStatus).toHaveBeenCalledTimes(1);
	});
});

describe('a Tauri host that has not downloaded the model', () => {
	it('offers no microphone, but does say what it would cost', async () => {
		pretendTauri();
		native.nativeAsrStatus.mockResolvedValue(NOT_DOWNLOADED);
		const { dictationAvailable, dictationDownloadBytes, dictationCoversLanguage } = await loadAsr();

		await expect(dictationAvailable('zh-CN')).resolves.toBe(false);
		// Settings must still be able to offer the download, and must still be
		// able to warn a Dutch learner that downloading it would change nothing.
		await expect(dictationDownloadBytes()).resolves.toBe(163_002_883);
		await expect(dictationCoversLanguage('zh-CN')).resolves.toBe(true);
	});

	it('starts routing natively the moment the download finishes', async () => {
		pretendTauri();
		native.nativeAsrStatus.mockResolvedValue({ ...NOT_DOWNLOADED });
		const { dictationAvailable, listen, preloadDictationModel } = await loadAsr();
		await dictationAvailable('zh-CN');
		expect(listen('zh-CN', handlers)).toBeUndefined();

		await preloadDictationModel();

		// Without this the button would stay hidden until the page next mounted,
		// on the one screen where the learner has just been told it is ready.
		await expect(dictationAvailable('zh-CN')).resolves.toBe(true);
		expect(listen('zh-CN', handlers)).toBeDefined();
		expect(native.nativeAsrStatus).toHaveBeenCalledTimes(1);
	});

	it('hands the progress listener to the install', async () => {
		pretendTauri();
		const { preloadDictationModel } = await loadAsr();
		const onProgress = () => {};
		await preloadDictationModel(onProgress);
		expect(native.installAsrModel).toHaveBeenCalledWith(onProgress);
	});

	it('stays unavailable when the install fails', async () => {
		pretendTauri();
		native.nativeAsrStatus.mockResolvedValue({ ...NOT_DOWNLOADED });
		native.installAsrModel.mockRejectedValueOnce(new Error('the download stopped early'));
		const { dictationAvailable, preloadDictationModel } = await loadAsr();
		await expect(preloadDictationModel()).rejects.toThrow('stopped early');
		await expect(dictationAvailable('zh-CN')).resolves.toBe(false);
	});
});

describe('a Tauri host with no recognizer at all', () => {
	/** A shell built without the `speech` feature: `asr_status` is not a registered command. */
	function recognizerlessHost(): void {
		pretendTauri();
		native.nativeAsrStatus.mockRejectedValue(new Error('Command asr_status not found'));
		vi.spyOn(console, 'warn').mockImplementation(() => {});
	}

	it('falls back to whatever the webview has, which here is nothing', async () => {
		recognizerlessHost();
		const { dictationAvailable, listen } = await loadAsr();

		await expect(dictationAvailable('zh-CN')).resolves.toBe(false);
		expect(listen('zh-CN', handlers)).toBeUndefined();
	});

	it('reports nothing to download rather than rejecting into Settings', async () => {
		recognizerlessHost();
		const { dictationDownloadBytes } = await loadAsr();

		// Settings fires this off unawaited, so a rejection would be an unhandled
		// one on a screen the learner is already looking at.
		await expect(dictationDownloadBytes()).resolves.toBe(0);
	});

	it('fails an explicit download with a reason, and never starts one', async () => {
		recognizerlessHost();
		const { preloadDictationModel } = await loadAsr();

		await expect(preloadDictationModel()).rejects.toThrow('no recognizer');
		expect(native.installAsrModel).not.toHaveBeenCalled();
	});

	it('warns once, however many times it is asked', async () => {
		recognizerlessHost();
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
		const { dictationAvailable } = await loadAsr();

		await dictationAvailable('zh-CN');
		await dictationAvailable('ja');

		expect(warn).toHaveBeenCalledTimes(1);
		expect(native.nativeAsrStatus).toHaveBeenCalledTimes(1);
	});
});

describe('listen without the probe', () => {
	it('takes the browser engine in a browser, because nothing needs asking there', async () => {
		pretendWebSpeech();
		const { listen } = await loadAsr();

		expect(listen('zh-CN', handlers)).toBeDefined();
		expect(native.dictateNatively).not.toHaveBeenCalled();
		expect(FakeRecognition.built).toBe(1);
	});

	it('starts nothing on a Tauri host, even one whose webview advertises Web Speech', async () => {
		// Android's WebView exposes `webkitSpeechRecognition` with no service behind it.
		pretendTauri();
		pretendWebSpeech();
		const { listen } = await loadAsr();

		expect(listen('zh-CN', handlers)).toBeUndefined();
		expect(native.dictateNatively).not.toHaveBeenCalled();
		expect(FakeRecognition.built).toBe(0);
	});
});
