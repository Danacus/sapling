import { describe, expect, it } from 'vitest';

import {
	accumulateZoom,
	clampPage,
	clampScale,
	DEFAULT_ZOOM,
	parsePosition,
	parseZoom,
	positionKey,
	serializePosition,
	wheelFactor,
	ZOOM_MAX,
	ZOOM_MIN,
	ZOOM_PRESETS,
	zoomChoice,
	zoomLabel,
	zoomOf,
	zoomOrigin,
	zoomStep
} from './position';

describe('zoom', () => {
	it('lists the fits first, then the scales, labelled', () => {
		expect(ZOOM_PRESETS.map((preset) => preset.label)).toEqual([
			'Fit page',
			'Fit width',
			'50%',
			'75%',
			'100%',
			'125%',
			'150%',
			'200%',
			'300%',
			'400%'
		]);
		expect(zoomLabel(0.874)).toBe('87%');
	});

	it('reads a zoom leniently and clamps a scale', () => {
		expect(parseZoom('page-fit')).toBe('page-fit');
		expect(parseZoom('page-width')).toBe('page-width');
		expect(parseZoom('1.25')).toBe(1.25);
		expect(parseZoom(1.5)).toBe(1.5);
		expect(parseZoom(40)).toBe(ZOOM_MAX);
		expect(parseZoom(0.01)).toBe(ZOOM_MIN);
		expect(parseZoom('auto')).toBeUndefined();
		expect(parseZoom('')).toBeUndefined();
		expect(parseZoom(-1)).toBeUndefined();
		expect(parseZoom(null)).toBeUndefined();
		expect(clampScale(3)).toBe(3);
	});

	it('keeps a fit as a fit, and rounds a scale as pdf.js does', () => {
		expect(zoomOf(0.8734, 'page-fit')).toBe('page-fit');
		expect(zoomOf(1.3, 'page-width')).toBe('page-width');
		expect(zoomOf(0.8734)).toBe(0.87);
		expect(zoomOf(1.25, '1.25')).toBe(1.25);
	});

	it('names the menu entry, or custom for a pinched scale', () => {
		expect(zoomChoice('page-fit')).toBe('page-fit');
		expect(zoomChoice(1.25)).toBe('1.25');
		expect(zoomChoice(1.37)).toBe('custom');
	});

	it('steps to the next preset scale either way, within the limits', () => {
		expect(zoomStep(1, 1)).toBe(1.25);
		expect(zoomStep(1, -1)).toBe(0.75);
		expect(zoomStep(1.1, 1)).toBe(1.25);
		expect(zoomStep(1.1, -1)).toBe(1);
		expect(zoomStep(0.874, 1)).toBe(1);
		expect(zoomStep(4, 1)).toBe(ZOOM_MAX);
		expect(zoomStep(ZOOM_MAX, 1)).toBe(ZOOM_MAX);
		expect(zoomStep(0.5, -1)).toBe(ZOOM_MIN);
	});

	it('makes a wheel delta a factor: down is out, one notch about 10%', () => {
		expect(wheelFactor(0, 0)).toBe(1);
		expect(wheelFactor(100, 0)).toBeCloseTo(Math.exp(-0.1));
		expect(wheelFactor(-100, 0)).toBeCloseTo(Math.exp(0.1));
		expect(wheelFactor(3, 1)).toBeCloseTo(Math.exp(-0.1));
		expect(wheelFactor(2, 0)).toBeCloseTo(Math.exp(-0.02));
		expect(wheelFactor(-1, 2)).toBeCloseTo(Math.exp(0.1));
	});

	it('accumulates factors until the rounded scale moves', () => {
		let step = accumulateZoom(0.5, 1, 1.004);
		expect(step.scale).toBeUndefined();
		step = accumulateZoom(0.5, step.pending, 1.004);
		expect(step.scale).toBeUndefined();
		step = accumulateZoom(0.5, step.pending, 1.01);
		expect(step).toEqual({ scale: 0.51, pending: 1 });
		expect(accumulateZoom(1, 1, 1.2)).toEqual({ scale: 1.2, pending: 1 });
	});

	it('clears the account at a limit', () => {
		expect(accumulateZoom(ZOOM_MAX, 1, 1.5)).toEqual({ scale: undefined, pending: 1 });
		expect(accumulateZoom(ZOOM_MIN, 1, 0.5)).toEqual({ scale: undefined, pending: 1 });
		expect(accumulateZoom(4.9, 1, 1.5)).toEqual({ scale: ZOOM_MAX, pending: 1 });
	});

	it('makes a client point the origin pdf.js expects', () => {
		expect(zoomOrigin({ x: 500, y: 300 }, { left: 200, top: 100 }, { left: 0, top: 0 })).toEqual([
			300, 200
		]);
		expect(zoomOrigin({ x: 500, y: 300 }, { left: 200, top: 100 }, { left: 8, top: 4 })).toEqual([
			308, 204
		]);
	});
});

describe('the remembered position', () => {
	it('keys a file by its size and name', () => {
		expect(positionKey({ name: 'HSK 1.pdf', size: 1234 })).toBe('ll.pdfPosition.1234:HSK 1.pdf');
		expect(positionKey({ name: 'HSK 1.pdf', size: 1235 })).not.toBe(
			positionKey({ name: 'HSK 1.pdf', size: 1234 })
		);
	});

	it('round-trips a page and a zoom', () => {
		for (const zoom of ['page-fit', 'page-width', 1.5] as const) {
			expect(parsePosition(serializePosition({ page: 12, zoom }))).toEqual({ page: 12, zoom });
		}
	});

	it('reads anything broken as nothing, and a bad zoom as the default', () => {
		expect(parsePosition(null)).toBeUndefined();
		expect(parsePosition('')).toBeUndefined();
		expect(parsePosition('{')).toBeUndefined();
		expect(parsePosition('7')).toBeUndefined();
		expect(parsePosition('{"page":0,"zoom":1}')).toBeUndefined();
		expect(parsePosition('{"page":2.5,"zoom":1}')).toBeUndefined();
		expect(parsePosition('{"page":3,"zoom":"auto"}')).toEqual({ page: 3, zoom: DEFAULT_ZOOM });
		expect(parsePosition('{"page":3}')).toEqual({ page: 3, zoom: DEFAULT_ZOOM });
	});
});

describe('clampPage', () => {
	it('keeps a page in the book, rounding a fraction', () => {
		expect(clampPage(0, 150)).toBe(1);
		expect(clampPage(400, 150)).toBe(150);
		expect(clampPage(20.6, 150)).toBe(21);
	});

	it('keeps the current page for something unreadable', () => {
		expect(clampPage(Number(''), 150, 21)).toBe(1);
		expect(clampPage(Number('abc'), 150, 21)).toBe(21);
	});
});
