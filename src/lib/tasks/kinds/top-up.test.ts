/** The refill chain end to end, on a real in-memory store and mock batches. */
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { nextChallenge, reviewCard, saveProfile, startPractice } from '$lib/db';
import { setBackendForTesting } from '$lib/db/backend';
import { makeTestBackend, type TestBackend, upsertItems } from '$lib/db/backend.testing';
import type { TaskContext } from '../types';
import { topUpTask } from './top-up';

const online = { canWrite: true, refilling: false };

function context(): TaskContext {
	return { signal: new AbortController().signal, step: vi.fn(), progress: vi.fn() };
}

let store: TestBackend;

beforeEach(async () => {
	store = await makeTestBackend();
	setBackendForTesting(store);
	await saveProfile({
		nativeLanguage: 'English',
		targetLanguage: 'Spanish',
		level: 'beginner',
		interests: [],
		model: 'mock',
		createdAt: 0
	});
	const words = ['perro', 'gato', 'casa', 'pan', 'agua', 'mesa'];
	await upsertItems(
		words.map((term) => ({
			id: term,
			kind: 'vocab',
			term,
			meaning: `meaning of ${term}`,
			introducedAt: 0
		}))
	);
	for (const word of words) await reviewCard(`read:${word}`, 3, 0);
	await startPractice({ romanizationMode: 'on', audio: false, readings: false });
});

describe('top-up', () => {
	it('writes what the waiting word needs, so practice goes on', async () => {
		expect(await nextChallenge(online)).toEqual({ kind: 'waiting', refill: true });
		const ctx = context();
		const result = await topUpTask.run(undefined, ctx);
		expect(result.added).toBeGreaterThan(0);
		expect(result.failedRequests).toBe(0);
		expect(ctx.step).toHaveBeenCalled();
		expect((await nextChallenge(online)).kind).toBe('challenge');
	});

	it('gives the words back when it fails, and practice says why it stopped', async () => {
		store.storeRefill = () => Promise.reject(new Error('The disk is full.'));
		await expect(topUpTask.run(undefined, context())).rejects.toThrow('The disk is full.');
		expect(await nextChallenge(online)).toEqual({
			kind: 'ended',
			reason: 'writeFailed',
			message: 'The disk is full.'
		});
		expect(await store.planRefill()).toBeDefined();
	});
});
