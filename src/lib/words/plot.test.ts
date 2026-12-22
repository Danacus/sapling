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
	it('stays the species it is, and only grows', () => {
		const item = word('mesa', 0.5);
		const [weak, strong] = [plantOf(item, 'solid', 0.5), plantOf(item, 'solid', 1)];
		expect(strong).toEqual({ ...weak, size: strong.size });
		expect(strong.size).toBeGreaterThan(weak.size);
	});

	it('is a tree for a grammar point and never for a word', () => {
		const trees = ['round', 'leaf', 'blossom'];
		for (let i = 0; i < 40; i++) {
			const item = word(`id-${i}`, 1);
			expect(trees).not.toContain(plantOf(item, 'solid', 1).species);
			expect(trees).toContain(plantOf({ ...item, kind: 'grammar' }, 'solid', 1).species);
		}
	});

	it('comes in many kinds', () => {
		const looks = Array.from({ length: 60 }, (_, i) => plantOf(word(`id-${i}`, 1), 'solid', 1));
		expect(new Set(looks.map((look) => look.species)).size).toBe(6);
	});
});
