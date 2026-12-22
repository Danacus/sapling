import { describe, expect, it } from 'vitest';

import { endingFor } from './ending';

describe('endingFor', () => {
	it('sends a learner with no words, or none learnt, somewhere that helps, with no retry', () => {
		const noWords = endingFor('noWords');
		expect(noWords.actions.map((a) => a.href)).toEqual(['/converse', '/chat']);
		expect(noWords.retry).toBe(false);
		const nothingLearnt = endingFor('nothingLearnt');
		expect(nothingLearnt.actions.map((a) => a.href)).toEqual(['/review']);
		expect(nothingLearnt.retry).toBe(false);
	});

	it('offers a retry when the connection or the next batch may change it', () => {
		expect(endingFor('offline')).toMatchObject({
			body: expect.stringMatching(/offline/),
			retry: true
		});
		expect(endingFor('nothingWritten').retry).toBe(true);
		expect(endingFor('writeFailed', 'No credit left.')).toEqual({
			body: 'No credit left.',
			actions: [],
			retry: true
		});
	});
});
