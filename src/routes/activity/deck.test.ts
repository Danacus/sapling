import { describe, expect, it } from 'vitest';

import { deckSeries } from './deck';

const midnight = (month: number, date: number) => new Date(2024, month - 1, date).getTime() / 1000;
const day = (day: string, due: number, cards = 0, mature = 0) => ({ day, due, cards, mature });

describe('deckSeries', () => {
	it('is empty without rows', () => {
		expect(deckSeries([], '2024-03-10')).toEqual({ xs: [], due: [], cards: [], mature: [] });
	});

	it('fills every day to today, holding the last values', () => {
		const series = deckSeries(
			[day('2024-03-09', 0, 1), day('2024-03-11', 3, 4, 1), day('2024-03-12', 1, 4, 2)],
			'2024-03-14'
		);
		expect(series.xs).toEqual([9, 10, 11, 12, 13, 14].map((date) => midnight(3, date)));
		expect(series.due).toEqual([0, 0, 3, 1, 1, 1]);
		expect(series.cards).toEqual([1, 1, 4, 4, 4, 4]);
		expect(series.mature).toEqual([0, 0, 1, 2, 2, 2]);
	});

	it('crosses a month end and ignores rows after today', () => {
		const series = deckSeries([day('2024-02-28', 2, 2), day('2024-03-02', 5, 6)], '2024-03-01');
		expect(series.xs).toEqual([midnight(2, 28), midnight(2, 29), midnight(3, 1)]);
		expect(series.due).toEqual([2, 2, 2]);
		expect(series.cards).toEqual([2, 2, 2]);
	});
});
