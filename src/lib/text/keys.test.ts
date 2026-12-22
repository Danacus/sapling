import { describe, expect, it } from 'vitest';

import { cardKey, readingKey, termKey } from './keys';

describe('termKey', () => {
	it('trims, lower-cases and normalizes to NFC', () => {
		expect(termKey('  Café  ')).toBe('café');
		expect(termKey('CAFÉ')).toBe('café');
		// The left-hand spelling is the decomposed one.
		expect(termKey('café')).toBe('café');
		expect(termKey('café')).toBe(termKey('café'));
	});

	it('collapses internal whitespace to single spaces', () => {
		expect(termKey('por   favor')).toBe('por favor');
		expect(termKey(' Por\tFavor ')).toBe('por favor');
	});

	it('does not fold diacritics: ecole is not the same word', () => {
		expect(termKey('ecole')).not.toBe(termKey('école'));
	});

	it('is empty for text made of nothing', () => {
		expect(termKey('   ')).toBe('');
	});
});

describe('readingKey', () => {
	it('strips all whitespace rather than collapsing it', () => {
		expect(readingKey('zì xíng chē')).toBe('zìxíngchē');
		expect(readingKey(' zìxíngchē ')).toBe('zìxíngchē');
		expect(readingKey('zì xíng chē')).toBe(readingKey('zìxíngchē'));
	});

	it('keeps tone marks, which are the whole difference between two readings', () => {
		expect(readingKey('cháng')).not.toBe(readingKey('zhǎng'));
		expect(readingKey('cháng')).not.toBe(readingKey('chang'));
	});

	it('ignores case and Unicode form', () => {
		expect(readingKey('Nǐ Hǎo')).toBe(readingKey('nǐhǎo'));
	});
});

describe('cardKey', () => {
	it('is the bare term when there is no reading', () => {
		expect(cardKey('长')).toBe('长');
		expect(cardKey('长', '')).toBe('长');
		expect(cardKey('长', null)).toBe('长');
	});

	it('tells two readings of one spelling apart', () => {
		expect(cardKey('长', 'cháng')).not.toBe(cardKey('长', 'zhǎng'));
		expect(cardKey('长', 'cháng')).toBe(cardKey(' 长 ', 'CHÁNG'));
	});

	it('does not collide a reading-less card with a read one', () => {
		expect(cardKey('长')).not.toBe(cardKey('长', 'cháng'));
	});
});
