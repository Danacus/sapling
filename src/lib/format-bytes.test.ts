import { describe, expect, it } from 'vitest';

import { formatBytes } from './format-bytes';

describe('formatBytes', () => {
	it('reports nothing as zero rather than a stray unit', () => {
		for (const bytes of [0, -1, Number.NaN]) expect(formatBytes(bytes)).toBe('0 kB');
	});

	it('never rounds something down to nothing', () => {
		expect(formatBytes(120)).toBe('1 kB');
	});

	it('uses decimal kB below a megabyte and MB above', () => {
		expect(formatBytes(150_000)).toBe('150 kB');
		expect(formatBytes(37_400_000)).toBe('37 MB');
		expect(formatBytes(100_000_000)).toBe('100 MB');
	});
});
