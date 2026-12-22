/**
 * The use cases through the wasm `llm` export over a real in-memory store: the
 * bridge itself. What each one decides is tested in Rust (`crates/sapling-llm`).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
	addWords,
	getAllItems,
	getConversation,
	getText,
	saveProfile,
	setBaseUrl,
	setApiKey,
	setModel
} from '$lib/db';
import { setBackendForTesting } from '$lib/db/backend';
import { makeTestBackend, type TestBackend } from '$lib/db/backend.testing';
import { fakeStorage } from '$lib/storage.testing';
import {
	glossWords,
	isMockMode,
	LlmError,
	sendChatMessage,
	sendTurn,
	startConversation,
	translateLine,
	wordGrid,
	writeText
} from './index';

const API_KEY = 'sk-secret';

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
});

describe('in mock mode', () => {
	it('is what node runs in', () => {
		expect(isMockMode()).toBe(true);
	});

	it('chats, and its tools write to the store', async () => {
		const turn = await sendChatMessage({ history: [], text: 'hola = hello\ngato = cat' });
		expect(turn.actions).toEqual([
			{ tool: 'add_words', summary: 'Added 2 words: hola, gato', ok: true }
		]);
		expect((await getAllItems()).map((item) => item.term).sort()).toEqual(['gato', 'hola']);
	});

	it('starts a conversation and stores each exchange', async () => {
		const id = await startConversation({ topic: 'food' });
		const exchange = await sendTurn({ conversationId: id, text: 'un helado' });
		const stored = await getConversation(id);
		expect(stored?.conversation.topic).toBe('food');
		expect(stored?.exchanges.at(-1)).toEqual(exchange);
	});

	it('writes a text into the library, saying what it is doing', async () => {
		const onProgress = vi.fn();
		const { id, title } = await writeText({ style: 'standard' }, { onProgress });
		expect((await getText(id))?.title).toBe(title);
		expect(onProgress.mock.calls.map(([step]) => step.id)).toEqual(['request', 'save']);
	});

	it('proposes only words the learner does not have', async () => {
		await addWords([{ term: 'casa', meaning: 'house' }]);
		const words = await wordGrid({ shown: [] });
		expect(words).toHaveLength(20);
		expect(words.map((word) => word.term)).not.toContain('casa');
	});

	it('rejects with what the store said', async () => {
		store.learner = () => Promise.reject(new Error('store is gone'));
		await expect(translateLine({ text: 'Hola.' })).rejects.toThrow('store is gone');
	});
});

describe('with a key', () => {
	const fetching = vi.fn<typeof fetch>();

	beforeEach(() => {
		vi.stubGlobal('localStorage', fakeStorage());
		setApiKey(API_KEY);
		vi.stubGlobal('fetch', fetching.mockReset());
		setModel('m');
		setBaseUrl('https://llm.example');
	});

	afterEach(() => vi.unstubAllGlobals());

	const reply = (content: string) =>
		new Response(JSON.stringify({ choices: [{ message: { content } }] }));

	it('sends the key to the endpoint and never to the store', async () => {
		const seen: unknown[] = [];
		setBackendForTesting(
			new Proxy(store, {
				get: (target, name: keyof TestBackend) => {
					const call = target[name] as (...args: unknown[]) => unknown;
					if (typeof call !== 'function') return call;
					return (...args: unknown[]) => (seen.push(args), call(...args));
				}
			})
		);
		fetching.mockImplementation(async () => reply('{"title":"T","paragraphs":["Hola."]}'));
		await writeText({});
		const [url, init] = fetching.mock.calls[0];
		expect(String(url)).toContain('https://llm.example');
		expect(JSON.stringify(init?.headers)).toContain(API_KEY);
		expect(JSON.stringify(seen)).not.toContain(API_KEY);
		expect(JSON.stringify(await store.query('SELECT * FROM events'))).not.toContain(API_KEY);
	});

	it('rebuilds a model failure as an LlmError', async () => {
		fetching.mockImplementation(async () => new Response('', { status: 401 }));
		const failed = glossWords({ words: [{ term: 'gato' }] });
		await expect(failed).rejects.toBeInstanceOf(LlmError);
	});

	it('gives up on an abort with the reason given, after one request', async () => {
		const abort = new AbortController();
		fetching.mockImplementation(async () => {
			abort.abort(new Error('stop'));
			throw new Error('aborted');
		});
		await expect(translateLine({ text: 'Hola.' }, { signal: abort.signal })).rejects.toThrow(
			'stop'
		);
		expect(fetching).toHaveBeenCalledTimes(1);
	});
});
