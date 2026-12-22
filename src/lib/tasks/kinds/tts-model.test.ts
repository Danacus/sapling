/**
 * The desktop host reports the same archive twice, down and unpacked; the bar must never go
 * backwards.
 */

import { describe, expect, it, vi } from 'vitest';
import type { DownloadProgress } from '$lib/host-progress';
import type { TaskProgress } from '../types';

type Tick = [file: string, loaded: number, total: number];

const tts = {
	voiceInstallPasses: vi.fn(() => 1),
	preloadVoice: vi.fn(
		async (_language: string, _onProgress?: (progress: DownloadProgress) => void) => {}
	)
};

vi.mock('$lib/tts', () => tts);

/** The pinned archive the desktop host downloads and then unpacks. */
const ARCHIVE = 364_816_464;
/** The browser's two runtime files, announced together and fetched in turn. */
const WASM = 11_903_250;
const DATA = 426_654_376;

async function bars(passes: number, ticks: Tick[]): Promise<TaskProgress[]> {
	tts.voiceInstallPasses.mockReturnValue(passes);
	tts.preloadVoice.mockImplementation(async (_language, onProgress) => {
		for (const [file, loaded, total] of ticks) {
			onProgress?.({ file, loaded, total });
		}
	});

	const drawn: TaskProgress[] = [];
	const { ttsModelTask } = await import('./tts-model');
	await ttsModelTask.run('Mandarin Chinese', {
		signal: new AbortController().signal,
		step: () => {},
		progress: (done, total, unit) => drawn.push({ done, total, unit })
	});
	return drawn;
}

/** How full the tray draws each bar — `done / total`, as `TaskTray` computes it. */
const fill = (drawn: TaskProgress[]) => drawn.map((bar) => bar.done / bar.total);

describe('tts-model progress', () => {
	it('crosses the model once on a host that downloads and then unpacks it', async () => {
		const drawn = await bars(2, [
			['kokoro-multi-lang-v1_1.tar.bz2', 0, ARCHIVE],
			['kokoro-multi-lang-v1_1.tar.bz2', ARCHIVE / 2, ARCHIVE],
			['kokoro-multi-lang-v1_1.tar.bz2', ARCHIVE, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', 0, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', ARCHIVE / 2, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', ARCHIVE, ARCHIVE]
		]);

		expect(drawn.map((bar) => bar.done)).toEqual([0, 91.2, 182.4, 182.4, 273.6, 364.8]);
		expect(new Set(drawn.map((bar) => bar.total))).toEqual(new Set([364.8]));
		expect(new Set(drawn.map((bar) => bar.unit))).toEqual(new Set(['MB']));
	});

	it('never goes backwards and ends full', async () => {
		const drawn = await bars(2, [
			['kokoro-multi-lang-v1_1.tar.bz2', 0, ARCHIVE],
			['kokoro-multi-lang-v1_1.tar.bz2', 4_194_304, ARCHIVE],
			['kokoro-multi-lang-v1_1.tar.bz2', 180_000_000, ARCHIVE],
			['kokoro-multi-lang-v1_1.tar.bz2', ARCHIVE, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', 0, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', 4_194_304, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', 300_000_000, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', ARCHIVE, ARCHIVE]
		]);

		const filled = fill(drawn);
		expect(filled).toEqual([...filled].sort((a, b) => a - b));
		expect(filled.at(-1)).toBe(1);
	});

	it('spans both runtime files from the moment they are announced, in the browser', async () => {
		const drawn = await bars(1, [
			['sherpa-onnx-wasm-main-tts.wasm', 0, WASM],
			['sherpa-onnx-wasm-main-tts.data', 0, DATA],
			['sherpa-onnx-wasm-main-tts.wasm', WASM, WASM],
			['sherpa-onnx-wasm-main-tts.data', DATA / 2, DATA],
			['sherpa-onnx-wasm-main-tts.data', DATA, DATA]
		]);

		// One pass, so the arithmetic is the plain sum it always was: both files
		// are announced before a byte moves, and the total never changes after.
		expect(drawn.map((bar) => bar.done)).toEqual([0, 0, 11.9, 225.2, 438.6]);
		expect(drawn.map((bar) => bar.total)).toEqual([11.9, 438.6, 438.6, 438.6, 438.6]);

		const filled = fill(drawn);
		expect(filled).toEqual([...filled].sort((a, b) => a - b));
		expect(filled.at(-1)).toBe(1);
	});

	it('fills the bar for an install the host had already done', async () => {
		const drawn = await bars(2, [
			['kokoro-multi-lang-v1_1.tar.bz2', ARCHIVE, ARCHIVE],
			['kokoro-multi-lang-v1_1 (unpacking)', ARCHIVE, ARCHIVE]
		]);

		expect(fill(drawn)).toEqual([0.5, 1]);
	});
});
