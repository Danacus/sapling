import { beforeEach, describe, expect, it, vi } from 'vitest';

import { fakeStorage } from '$lib/storage.testing';

const PHRASE = 'ABCDEFGHJKMNPQRSTVWX';

/**
 * `url.ts` reads the environment once at load, so it is stubbed before the import; the reset
 * drops the wasm glue too.
 */
async function loadConfig(syncUrl: string | undefined) {
	vi.resetModules();
	if (syncUrl === undefined) vi.stubEnv('VITE_SYNC_URL', '');
	else vi.stubEnv('VITE_SYNC_URL', syncUrl);
	(await import('$lib/db/backend.testing')).loadWasmCore();
	return import('./config');
}

describe('sync configuration', () => {
	beforeEach(() => {
		vi.unstubAllEnvs();
		vi.unstubAllGlobals();
		vi.stubGlobal('localStorage', fakeStorage());
	});

	it('is off until the learner turns sync on', async () => {
		const config = await loadConfig('https://sync.example.test');
		expect(config.isSyncEnabled()).toBe(false);
	});

	it('is on, with the phrase, once sync is enabled', async () => {
		const config = await loadConfig('https://sync.example.test');
		config.setSyncPhrase(PHRASE);
		config.setSyncEnabled(true);

		expect(config.isSyncEnabled()).toBe(true);
		expect(config.getSyncPhrase()).toBe(PHRASE);
	});

	it('stays off when the build has no backend, however enabled the device is', async () => {
		const config = await loadConfig(undefined);
		config.setSyncPhrase(PHRASE);
		config.setSyncEnabled(true);
		expect(config.isSyncEnabled()).toBe(false);
	});

	it('goes quiet again when sync is switched off, but keeps the phrase', async () => {
		const config = await loadConfig('https://sync.example.test');
		config.setSyncPhrase(PHRASE);
		config.setSyncEnabled(true);
		config.setSyncEnabled(false);

		expect(config.isSyncEnabled()).toBe(false);
		// Kept on purpose: switching back on must rejoin the same library rather
		// than stranding the device in a fresh empty one.
		expect(config.getSyncPhrase()).toBe(PHRASE);
	});

	it('accepts a phrase in the form a learner would actually type it', async () => {
		const config = await loadConfig('https://sync.example.test');
		config.setSyncPhrase('  abcde-fghjk-mnpqr-stvwx  ');
		config.setSyncEnabled(true);
		expect(config.getSyncPhrase()).toBe(PHRASE);
	});
});
