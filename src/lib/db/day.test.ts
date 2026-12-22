import { describe, expect, it } from 'vitest';

import { localDay, localHour } from './day';

describe('localDay', () => {
	it('names the local calendar day', () => {
		expect(localDay(new Date(2026, 7, 23, 12).getTime())).toBe('2026-08-23');
	});
});

describe('localHour', () => {
	it('is the start of the local hour holding the instant', () => {
		const start = new Date(2026, 7, 23, 14).getTime();
		expect(localHour(start)).toBe(start);
		expect(localHour(start + 59 * 60_000 + 59_999)).toBe(start);
		expect(localHour(start + 60 * 60_000)).toBe(start + 60 * 60_000);
	});
});
