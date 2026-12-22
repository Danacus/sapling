import { describe, expect, it } from 'vitest';

import { card } from '$lib/srs/memory.testing';
import type { KnowledgeItem } from '$lib/types';

import { bedsOf, plantOf } from './plot';
import { toWordRow } from './view';

const word = (id: string, strength: number, introducedAt = 0): KnowledgeItem => ({
	id,
	kind: 'vocab',
	term: id,
	meaning: id,
	introducedAt,
	cards: { read: card({ strength }), recall: card({ strength: 0 }) }
});

describe('the beds', () => {
	it('puts every word in exactly one bed, by the strength of its read card', () => {
		const rows = [word('a', 0), word('b', 0.3), word('c', 0.9)].map((item) => toWordRow(item, 0));
		const beds = bedsOf(rows);
		expect(beds.new.map((row) => row.item.id)).toEqual(['a']);
		expect(beds.young.map((row) => row.item.id)).toEqual(['b']);
		expect(beds.solid.map((row) => row.item.id)).toEqual(['c']);
	});

	it('puts the latest planted first', () => {
		const rows = [word('old', 0, 1), word('new', 0, 2)].map((item) => toWordRow(item, 0));
		expect(bedsOf(rows).new.map((row) => row.item.id)).toEqual(['new', 'old']);
	});
});

describe('a plant', () => {
	const ids = Array.from({ length: 60 }, (_, i) => `id-${i}`);
	const TREES = ['round', 'leaf', 'blossom'];
	const at = (id: string, strength: number, stability: number) =>
		plantOf(id, 'solid', { strength, stability });

	it('keeps its flower while it grows', () => {
		const [weak, strong] = [at('mesa', 0.5, 5), at('mesa', 1, 40)];
		expect(strong).toEqual({ ...weak, size: strong.size });
		expect(strong.size).toBeGreaterThan(weak.size);
	});

	it('is a tree once it has held for long enough, however its strength sags', () => {
		for (const id of ids) {
			expect(TREES).not.toContain(at(id, 1, 59).species);
			expect(TREES).toContain(at(id, 1, 60).species);
			expect(at(id, 0.6, 60).species).toBe(at(id, 1, 60).species);
		}
	});

	it('comes in many kinds', () => {
		expect(new Set(ids.map((id) => at(id, 1, 5).species)).size).toBe(6);
		expect(new Set(ids.map((id) => at(id, 1, 90).species)).size).toBe(3);
	});
});
