import { describe, expect, it } from 'vitest';

import { backlogSeries } from './backlog';

const midnight = (month: number, date: number) => new Date(2024, month - 1, date).getTime() / 1000;

describe('backlogSeries', () => {
	it('is empty without rows', () => {
		expect(backlogSeries([], '2024-03-10')).toEqual([[], []]);
	});

	it('fills every day to today, holding the last value', () => {
		const [xs, ys] = backlogSeries(
			[
				{ day: '2024-03-09', due: 0 },
				{ day: '2024-03-11', due: 3 },
				{ day: '2024-03-12', due: 1 }
			],
			'2024-03-14'
		);
		expect(xs).toEqual([9, 10, 11, 12, 13, 14].map((date) => midnight(3, date)));
		expect(ys).toEqual([0, 0, 3, 1, 1, 1]);
	});

	it('crosses a month end and ignores rows after today', () => {
		const [xs, ys] = backlogSeries(
			[
				{ day: '2024-02-28', due: 2 },
				{ day: '2024-03-02', due: 5 }
			],
			'2024-03-01'
		);
		expect(xs).toEqual([midnight(2, 28), midnight(2, 29), midnight(3, 1)]);
		expect(ys).toEqual([2, 2, 2]);
	});
});
