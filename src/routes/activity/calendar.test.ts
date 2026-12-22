import { describe, expect, it } from 'vitest';

import type { StudySession } from '$lib/types';

import { monthCalendar, monthOf, percent, shiftMonth, studyAmount } from './calendar';

describe('the month grid', () => {
	it('is Monday-first with empty cells around the month', () => {
		const days = monthCalendar('2024-03');
		expect(days).toHaveLength(35);
		expect(days.slice(0, 5)).toEqual([null, null, null, null, '2024-03-01']);
		expect(days.at(-1)).toBe('2024-03-31');
	});

	it('moves across years', () => {
		expect(monthOf('2024-03-13')).toBe('2024-03');
		expect(shiftMonth('2024-01', -1)).toBe('2023-12');
		expect(shiftMonth('2024-12', 1)).toBe('2025-01');
	});
});

describe('the study log', () => {
	it('measures each mode in its own unit', () => {
		const amount = (mode: StudySession['mode'], numbers: Partial<StudySession>) =>
			studyAmount({
				id: mode,
				at: 0,
				mode,
				minutes: 0,
				answers: 0,
				words: 0,
				characters: 0,
				reviews: 0,
				...numbers
			});
		expect(amount('practice', { answers: 1 })).toBe('1 answer');
		expect(amount('words', { words: 6 })).toBe('6 words');
		expect(amount('writing', { characters: 5 })).toBe('5 characters');
		expect(amount('input', { minutes: 12.5 })).toBe('12.5 min');
		expect(amount('review', { minutes: 4, reviews: 9 })).toBe('4 min');
	});

	it('has no percentage of nothing', () => {
		expect(percent(2, 3)).toBe(67);
		expect(percent(0, 0)).toBe(0);
	});
});
