import { describe, expect, it } from 'vitest';

import { layoutBoxes, strokeBoxes } from './boxes';

describe('layoutBoxes', () => {
	it('gives one box a part, nested ones in order', () => {
		expect(layoutBoxes('⿰讠青')).toHaveLength(2);
		const [top, cover, child] = layoutBoxes('⿱⿱⺍冖子');
		expect(top.y).toBeLessThan(cover.y);
		expect(cover.y).toBeLessThan(child.y);
	});

	it('puts an enclosed part inside its frame', () => {
		const [frame, inner] = layoutBoxes('⿴囗玉');
		expect(inner.x).toBeGreaterThan(frame.x);
		expect(inner.x + inner.width).toBeLessThan(frame.x + frame.width);
	});
});

describe('strokeBoxes', () => {
	it('bounds each part’s strokes, y turned down', () => {
		const boxes = strokeBoxes(
			[
				[
					[100, 800],
					[200, 700]
				],
				[
					[600, 100],
					[700, 100]
				]
			],
			[0, 1]
		);
		expect(boxes[0]).toEqual({ x: 56, y: 56, width: 188, height: 188 });
		expect(boxes[1].y).toBe(756);
	});
});
