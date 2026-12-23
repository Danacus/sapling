import { describe, expect, it } from 'vitest';

import { endingFor } from './ending';

describe('endingFor', () => {
	it('sends a learner with no words, or none reviewed today, somewhere that helps, with no retry', () => {
		const noWords = endingFor('noWords');
		expect(noWords.actions.map((a) => a.href)).toEqual(['/converse', '/chat']);
		expect(noWords.retry).toBe(false);
		const nothingReviewed = endingFor('nothingReviewed');
		expect(nothingReviewed.actions.map((a) => a.href)).toEqual(['/review']);
		expect(nothingReviewed.retry).toBe(false);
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
