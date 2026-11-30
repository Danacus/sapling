import { describe, expect, it } from 'vitest';

import type { ReviewSettings } from '$lib/types';

import { formOf, settingsOf, type ReviewForm } from './options';

/** What `getReviewSettings` answers for a profile that never set anything. */
const FILLED: ReviewSettings = {
	templates: {
		read: { entry: 0, retention: 0.9 },
		recall: { entry: 7, retention: 0.9 },
		listen: { entry: 3, retention: 0.9 },
		write: { entry: 7, retention: 0.9 }
	},
	decks: {
		words: { newPerDay: 20, reviewOrder: 'weakest' },
		writing: { newPerDay: 5 }
	}
};

function parsed(form: ReviewForm, writing = false): ReviewSettings {
	const result = settingsOf(form, FILLED, writing);
	if (!result.ok) throw new Error(result.error);
	return result.settings;
}

function errorOf(form: ReviewForm): string {
	const result = settingsOf(form, FILLED, false);
	return result.ok ? '' : result.error;
}

describe('the review options form', () => {
	it('shows the defaults with no review limit', () => {
		const form = formOf(FILLED);
		expect(form.newPerDay).toBe('20');
		expect(form.reviewsPerDay).toBe('');
		expect(form.reviewOrder).toBe('weakest');
		expect(form.templates.recall).toEqual({ retention: '90', on: true, days: '7' });
		expect(form.templates.read.on).toBe(true);
	});

	it('saves an untouched form as the settings it came from', () => {
		expect(parsed(formOf(FILLED))).toEqual(FILLED);
	});

	it('writes a review limit and order, and a blank limit leaves none', () => {
		const form = formOf(FILLED);
		form.reviewsPerDay = ' 50 ';
		form.reviewOrder = 'strongest';
		const capped = parsed(form);
		expect(capped.decks.words).toEqual({
			newPerDay: 20,
			reviewOrder: 'strongest',
			reviewsPerDay: 50
		});

		const again = formOf(capped);
		expect(again.reviewsPerDay).toBe('50');
		again.reviewsPerDay = '';
		expect(parsed(again).decks.words).not.toHaveProperty('reviewsPerDay');
	});

	it('turns a template off and back on, keeping its days', () => {
		const form = formOf(FILLED);
		form.templates.listen.on = false;
		form.templates.read.on = false;
		const off = parsed(form);
		expect(off.templates.listen).toEqual({ entry: 'off', retention: 0.9 });
		expect(off.templates.read).toEqual({ entry: 'off', retention: 0.9 });

		const back = formOf(off);
		expect(back.templates.listen).toEqual({ retention: '90', on: false, days: '3' });
		back.templates.listen.on = true;
		back.templates.listen.days = '1.5';
		expect(parsed(back).templates.listen).toEqual({ entry: 1.5, retention: 0.9 });
	});

	it('reads retention as a percentage within what FSRS accepts', () => {
		const form = formOf(FILLED);
		form.templates.recall.retention = '85';
		expect(parsed(form).templates.recall?.retention).toBeCloseTo(0.85);
		for (const bad of ['69', '100', '', 'high']) {
			form.templates.recall.retention = bad;
			expect(errorOf(form)).toMatch(/Recall: retention/);
		}
	});

	it('refuses counts that are not whole numbers', () => {
		const form = formOf(FILLED);
		form.newPerDay = '-1';
		expect(errorOf(form)).toMatch(/New cards/);
		form.newPerDay = '10';
		form.reviewsPerDay = '2.5';
		expect(errorOf(form)).toMatch(/Reviews per day/);
		form.reviewsPerDay = '';
		form.templates.recall.days = '';
		expect(errorOf(form)).toMatch(/Recall: the threshold/);
		form.templates.recall.on = false;
		// An off template needs no days.
		expect(errorOf(form)).toBe('');
	});

	it('changes the Writing deck only where its field is shown', () => {
		const form = formOf(FILLED);
		form.writingNewPerDay = '8';
		expect(parsed(form).decks.writing).toEqual({ newPerDay: 5 });
		expect(parsed(form, true).decks.writing).toEqual({ newPerDay: 8 });
		expect(parsed(form, true).templates.write).toEqual(FILLED.templates.write);
	});
});
