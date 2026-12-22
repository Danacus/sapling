import { describe, expect, it, vi } from 'vitest';

const log: string[] = [];
vi.mock('$lib/sync', () => ({
	runSync: async () => {
		log.push('sync starts');
		await Promise.resolve();
		log.push('sync ends');
	}
}));
vi.mock('$lib/taal', () => ({ pushTaal: async () => void log.push('taal') }));

const { singleFlight } = await import('./flight');
const { syncRemotes } = await import('./index');

function deferred() {
	let resolve!: () => void;
	const promise = new Promise<void>((done) => (resolve = done));
	return { promise, resolve };
}

describe('syncRemotes', () => {
	it('sends to Taal only once sync has pulled', async () => {
		log.length = 0;
		await syncRemotes();
		expect(log).toEqual(['sync starts', 'sync ends', 'taal']);
	});

	it('turns three overlapping triggers into two passes', async () => {
		log.length = 0;
		await Promise.all([syncRemotes(), syncRemotes(), syncRemotes()]);
		expect(log.filter((entry) => entry === 'taal')).toHaveLength(2);
	});
});

describe('singleFlight', () => {
	it('runs now, queues one behind a running run, and joins later calls to it', async () => {
		const gate = deferred();
		let runs = 0;
		const job = singleFlight(async (label: string) => {
			runs += 1;
			if (runs === 1) await gate.promise;
			return `${label}#${runs}`;
		});

		const first = job('a');
		const second = job('b');
		const third = job('c');
		expect(third).toBe(second);
		expect(runs).toBe(1);

		gate.resolve();
		// The queued run takes the arguments of the call that queued it.
		expect(await first).toBe('a#1');
		expect(await second).toBe('b#2');
		expect(await job('d')).toBe('d#3');
	});

	it('starts the queued run even when the running one rejects', async () => {
		const gate = deferred();
		let runs = 0;
		const job = singleFlight(async () => {
			runs += 1;
			if (runs === 1) {
				await gate.promise;
				throw new Error('first failed');
			}
			return runs;
		});

		const first = job();
		const second = job();
		gate.resolve();

		await expect(first).rejects.toThrow('first failed');
		expect(await second).toBe(2);
	});
});
