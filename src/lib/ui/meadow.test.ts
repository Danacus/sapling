import { describe, expect, it } from 'vitest';

import { groundAt, plantsFor, plantsOf } from './meadow';

describe('the meadow', () => {
	it('grows one plant per word at first and never shrinks as words are added', () => {
		expect([0, 1, 12].map((count) => plantsFor(count, 26))).toEqual([0, 1, 12]);
		for (let count = 1; count < 500; count++) {
			expect(plantsFor(count, 26)).toBeGreaterThanOrEqual(plantsFor(count - 1, 26));
		}
		expect(plantsFor(100_000, 26)).toBe(26);
	});

	it('leaves every plant where it was when a word joins', () => {
		const before = plantsOf({ new: 2, young: 3, solid: 5 });
		const after = plantsOf({ new: 3, young: 3, solid: 6 });
		expect(after).toHaveLength(before.length + 2);
		expect(after).toEqual(expect.arrayContaining(before));
	});

	it('keeps every plant on ground inside the scene', () => {
		for (const { row, x } of plantsOf({ new: 99, young: 99, solid: 999 })) {
			expect(x).toBeGreaterThanOrEqual(0);
			expect(x).toBeLessThan(1);
			expect(groundAt(row, x)).toBeGreaterThan(0);
			expect(groundAt(row, x)).toBeLessThan(0.75);
		}
	});
});
