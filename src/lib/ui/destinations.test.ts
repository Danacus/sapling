import { describe, expect, it } from 'vitest';

import { DESTINATIONS, destinationOf, travelBetween } from './destinations';

describe('destinations', () => {
	it('own their own page', () => {
		DESTINATIONS.forEach(({ href }, index) => expect(destinationOf(href)).toBe(index));
	});

	it('move the way they lie in the navigation', () => {
		expect(travelBetween('/', '/review')).toBe('forward');
		expect(travelBetween('/words', '/learn')).toBe('back');
	});

	it('move in and out of a page inside one', () => {
		expect(travelBetween('/review', '/review/words')).toBe('forward');
		expect(travelBetween('/activity', '/')).toBe('back');
		expect(travelBetween('/read', '/chat')).toBe('none');
	});
});
