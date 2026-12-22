import { describe, expect, it } from 'vitest';

import { card } from './memory.testing';
import { isCardDue } from './scheduler';

const NOW = Date.UTC(2026, 0, 1);

describe('isCardDue', () => {
	it("compares against the caller's now, not the read's", () => {
		const owed = card({ due: NOW });
		expect(isCardDue(owed, NOW - 1)).toBe(false);
		expect(isCardDue(owed, NOW)).toBe(true);
	});

	it('is false for a card never reviewed: it is new, not owed', () => {
		expect(isCardDue(undefined, NOW)).toBe(false);
	});
});
