import { describe, expect, it } from 'vitest';
import { TASK_KINDS } from './registry';
import type { TaskKind } from './registry';
import type { InputOf } from './runner';
import { captionsTask } from './kinds/captions';
import { topUpTask } from './kinds/top-up';
import { transcribeTask } from './kinds/transcribe';

/** One well-formed input per kind, so every `title` can be called. */
const FAKE_INPUTS: { [K in TaskKind]: InputOf<(typeof TASK_KINDS)[K]> } = {
	'top-up': undefined,
	'read-generate': { style: 'standard' },
	captions: { videoId: 'abcdefghijk', lang: 'ja', name: 'Japanese', auto: false },
	transcribe: { file: new File([], 'game.webm'), tag: 'zh-CN' },
	'tts-model': 'Mandarin Chinese',
	'asr-model': undefined
};

describe('TASK_KINDS', () => {
	it('every kind has a title, a run, a summary and a serial flag', () => {
		for (const [name, def] of Object.entries(TASK_KINDS)) {
			expect(typeof def.title, name).toBe('function');
			expect(typeof def.run, name).toBe('function');
			expect(typeof def.summary, name).toBe('function');
			expect(typeof def.serial, name).toBe('boolean');
		}
	});

	it('every kind titles a fake input without throwing, in the learner’s terms', () => {
		for (const kind of Object.keys(TASK_KINDS) as TaskKind[]) {
			const def = TASK_KINDS[kind] as { title(input: unknown): string };
			const title = def.title(FAKE_INPUTS[kind]);
			expect(title, kind).toMatch(/\S/);
		}
	});

	it('names the same kinds the fake-input table does', () => {
		expect(Object.keys(TASK_KINDS).sort()).toEqual(Object.keys(FAKE_INPUTS).sort());
	});
});

describe('top-up summary', () => {
	it('counts what landed', () => {
		expect(topUpTask.summary({ added: 1, failedRequests: 0 })).toBe('1 challenge added');
		expect(topUpTask.summary({ added: 8, failedRequests: 0 })).toBe('8 challenges added');
	});
	it('mentions failed requests only when there were some', () => {
		expect(topUpTask.summary({ added: 6, failedRequests: 2 })).toBe(
			'6 challenges added — 2 requests failed'
		);
	});
});

describe('captions summary and title', () => {
	it('counts the lines the track cut into', () => {
		expect(captionsTask.summary({ name: 'Japanese', text: '{}', lines: 1 })).toBe(
			'1 line from Japanese'
		);
		expect(captionsTask.summary({ name: 'Japanese', text: '{}', lines: 3 })).toBe(
			'3 lines from Japanese'
		);
	});

	it('titles by the track, which is what the learner picked', () => {
		expect(
			captionsTask.title({ videoId: 'abcdefghijk', lang: 'ja', name: 'Japanese', auto: true })
		).toBe('Captions · Japanese');
	});

	it('cannot be cancelled, because a child process the host is waiting on cannot', () => {
		expect(captionsTask.cancellable).toBe(false);
	});
});

describe('transcribe summary and title', () => {
	it('titles by the file and says where the lines came from', () => {
		expect(transcribeTask.title({ file: new File([], 'game.webm'), tag: 'zh' })).toBe(
			'Transcribe · game.webm'
		);
		const base = { name: 'game.webm (transcribed)', text: '' };
		expect(transcribeTask.summary({ ...base, lines: 1, read: 0 })).toBe('1 line heard');
		expect(transcribeTask.summary({ ...base, lines: 40, read: 31 })).toBe(
			'40 lines, 31 read off the screen'
		);
	});
});
