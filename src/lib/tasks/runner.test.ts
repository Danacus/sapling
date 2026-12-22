import { describe, expect, it, vi } from 'vitest';
import { LlmError } from '$lib/llm';
import { MAX_KEPT_TASKS, createRunner } from './runner';
import type { TaskContext, TaskKindDef } from './types';

interface Gate<R = string> {
	resolve: (value: R) => void;
	reject: (cause: unknown) => void;
	ctx: TaskContext;
	input: unknown;
}

/** A kind whose every run parks until the test releases it. */
function gated<R = string>(serial: boolean, extra: Partial<TaskKindDef<unknown, R>> = {}) {
	const gates: Gate<R>[] = [];
	const def: TaskKindDef<unknown, R> = {
		serial,
		title: (input) => `job ${String(input)}`,
		summary: (result) => `got ${String(result)}`,
		run: (input, ctx) =>
			new Promise<R>((resolve, reject) => {
				gates.push({ resolve, reject, ctx, input });
			}),
		...extra
	};
	return { def, gates };
}

function clock() {
	let t = 1000;
	return { now: () => t, tick: (ms: number) => (t += ms) };
}

function ids() {
	let n = 0;
	return () => `t${++n}`;
}

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

describe('createRunner: lifecycle', () => {
	it('runs a task through queued → running → done and summarises it', async () => {
		const c = clock();
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { now: c.now, newId: ids() });

		const onDone = vi.fn();
		runner.start('slow', 'a', onDone);
		const [running] = runner.list();
		expect(running).toMatchObject({
			id: 't1',
			kind: 'slow',
			title: 'job a',
			status: 'running',
			startedAt: 1000,
			cancellable: true
		});

		c.tick(500);
		slow.gates[0].resolve('ok');
		await flush();
		expect(onDone).toHaveBeenCalledExactlyOnceWith('ok');
		expect(runner.list()[0]).toMatchObject({ status: 'done', finishedAt: 1500, summary: 'got ok' });
	});

	it('closes steps in order and the last one on settle', async () => {
		const c = clock();
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { now: c.now, newId: ids() });
		runner.start('slow', 'a');
		const { ctx, resolve } = slow.gates[0];

		ctx.step('one', 'First');
		c.tick(100);
		ctx.step('two', 'Second');
		expect(runner.list()[0].steps).toEqual([
			{ id: 'one', label: 'First', startedAt: 1000, endedAt: 1100 },
			{ id: 'two', label: 'Second', startedAt: 1100 }
		]);

		c.tick(50);
		resolve('ok');
		await flush();
		expect(runner.list()[0].steps[1]).toEqual({
			id: 'two',
			label: 'Second',
			startedAt: 1100,
			endedAt: 1150
		});
	});

	it('records progress and replaces it on every report', () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		const { ctx } = slow.gates[0];

		ctx.progress(1, 4, 'calls');
		expect(runner.list()[0].progress).toEqual({ done: 1, total: 4, unit: 'calls' });
		ctx.progress(3, 4);
		expect(runner.list()[0].progress).toEqual({ done: 3, total: 4 });
	});

	it('fails with the error message, and an LlmError message verbatim', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });

		for (const job of ['a', 'b', 'c']) runner.start('slow', job);
		slow.gates[0].reject(new LlmError('rate-limit', 'Too many requests. Try again in a minute.'));
		slow.gates[1].reject(new Error('boom'));
		slow.gates[2].reject('not an error');
		await flush();

		expect(runner.list().map(({ status, error }) => [status, error])).toEqual([
			['failed', 'Too many requests. Try again in a minute.'],
			['failed', 'boom'],
			['failed', 'Something went wrong.']
		]);
	});

	it('treats a run that throws synchronously as a failure', async () => {
		const runner = createRunner(
			{
				bad: {
					serial: false,
					title: () => 'bad',
					summary: () => '',
					run: () => {
						throw new Error('sync');
					}
				} satisfies TaskKindDef<undefined, void>
			},
			{ newId: ids() }
		);
		runner.start('bad', undefined);
		await flush();
		expect(runner.list()[0]).toMatchObject({ status: 'failed', error: 'sync' });
	});

	it('maps an AbortError thrown by the job to cancelled', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		const abort = new Error('aborted');
		abort.name = 'AbortError';
		slow.gates[0].reject(abort);
		await flush();
		expect(runner.list()[0].status).toBe('cancelled');
	});
});

describe('createRunner: cancel', () => {
	it('settles a running task as cancelled at once, fires its signal, and drops a late result', async () => {
		const c = clock();
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { now: c.now, newId: ids() });
		const onDone = vi.fn();
		runner.start('slow', 'a', onDone);
		slow.gates[0].ctx.step('one', 'First');

		c.tick(30);
		runner.cancel('t1');
		expect(slow.gates[0].ctx.signal.aborted).toBe(true);
		expect(runner.list()[0]).toMatchObject({ status: 'cancelled', finishedAt: 1030 });
		expect(runner.list()[0].steps[0].endedAt).toBe(1030);

		// The job resolves anyway, later: nothing changes.
		slow.gates[0].resolve('late');
		await flush();
		expect(runner.list()[0].status).toBe('cancelled');
		expect(runner.list()[0].summary).toBeUndefined();
		expect(onDone).not.toHaveBeenCalled();
	});

	it('cancels a queued task without ever running it', async () => {
		const slow = gated(true);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		runner.start('slow', 'b');
		expect(runner.list()[1].status).toBe('queued');

		runner.cancel('t2');
		expect(runner.list()[1].status).toBe('cancelled');
		expect(slow.gates).toHaveLength(1);

		slow.gates[0].resolve('ok');
		await flush();
		expect(runner.list().map((task) => task.status)).toEqual(['done', 'cancelled']);
	});

	it('is a no-op on a settled task', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		slow.gates[0].resolve('ok');
		await flush();
		runner.cancel('t1');
		expect(runner.list()[0].status).toBe('done');
	});
});

describe('createRunner: serial kinds', () => {
	it('queues a second task of a serial kind and starts it when the first settles', async () => {
		const slow = gated(true);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		runner.start('slow', 'b');
		expect(runner.list().map((task) => task.status)).toEqual(['running', 'queued']);
		expect(slow.gates).toHaveLength(1);

		slow.gates[0].resolve('ok');
		await flush();
		expect(runner.list().map((task) => task.status)).toEqual(['done', 'running']);
		expect(slow.gates).toHaveLength(2);
		expect(slow.gates[1].input).toBe('b');
	});

	it('starts the next queued task when the running one is cancelled', () => {
		const slow = gated(true);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		runner.start('slow', 'b');
		runner.cancel('t1');
		expect(runner.list().map((task) => task.status)).toEqual(['cancelled', 'running']);
	});

	it('runs different kinds concurrently, and a non-serial kind concurrently with itself', () => {
		const slow = gated(true);
		const quick = gated(false);
		const runner = createRunner({ slow: slow.def, quick: quick.def }, { newId: ids() });
		runner.start('slow', 'a');
		runner.start('quick', 'b');
		runner.start('quick', 'c');
		expect(runner.list().map((task) => task.status)).toEqual(['running', 'running', 'running']);
	});
});

describe('createRunner: retry, dismiss, cap, subscribe', () => {
	it('retries a failed task as the same task, and hands its result to who started it', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		const onDone = vi.fn();
		runner.start('slow', 'a', onDone);
		slow.gates[0].ctx.step('one', 'First');
		slow.gates[0].reject(new Error('boom'));
		await flush();
		expect(onDone).not.toHaveBeenCalled();

		runner.retry('t1');
		expect(runner.list()).toHaveLength(1);
		expect(runner.list()[0]).toMatchObject({ id: 't1', status: 'running', steps: [] });
		expect(runner.list()[0].error).toBeUndefined();
		expect(slow.gates[1].input).toBe('a');

		slow.gates[1].resolve('ok');
		await flush();
		expect(onDone).toHaveBeenCalledExactlyOnceWith('ok');
	});

	it('ignores the cancelled run a retry replaced', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		const onDone = vi.fn();
		runner.start('slow', 'a', onDone);
		runner.cancel('t1');
		runner.retry('t1');

		slow.gates[0].ctx.progress(9, 9);
		slow.gates[0].resolve('stale');
		await flush();
		expect(runner.list()[0].status).toBe('running');
		expect(runner.list()[0].progress).toBeUndefined();

		slow.gates[1].resolve('fresh');
		await flush();
		expect(onDone).toHaveBeenCalledExactlyOnceWith('fresh');
	});

	it('does not retry a running, done or unknown task', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		runner.retry('t1');
		slow.gates[0].resolve('ok');
		await flush();
		runner.retry('t1');
		runner.retry('nope');
		expect(slow.gates).toHaveLength(1);
	});

	it('dismisses only settled tasks', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		runner.start('slow', 'a');
		runner.dismiss('t1');
		expect(runner.list()).toHaveLength(1);
		slow.gates[0].resolve('ok');
		await flush();
		runner.dismiss('t1');
		expect(runner.list()).toHaveLength(0);
	});

	it('keeps at most MAX_KEPT_TASKS settled tasks, dropping the oldest', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids(), maxKept: 3 });
		for (let i = 0; i < 5; i++) runner.start('slow', String(i));
		// A running one is never dropped, however many settled ones there are.
		for (let i = 0; i < 4; i++) slow.gates[i].resolve('ok');
		await flush();
		expect(runner.list().map((task) => task.id)).toEqual(['t2', 't3', 't4', 't5']);
		expect(runner.list()[3].status).toBe('running');
		expect(MAX_KEPT_TASKS).toBe(20);
	});

	it('notifies subscribers with a fresh list on every change, until unsubscribed', async () => {
		const slow = gated(false);
		const runner = createRunner({ slow: slow.def }, { newId: ids() });
		const seen: string[][] = [];
		const stop = runner.subscribe((tasks) => seen.push(tasks.map((task) => task.status)));

		runner.start('slow', 'a');
		slow.gates[0].ctx.step('one', 'First');
		slow.gates[0].ctx.progress(1, 2);
		slow.gates[0].resolve('ok');
		await flush();
		expect(seen).toEqual([['running'], ['running'], ['running'], ['done']]);
		expect(seen[0]).not.toBe(seen[1]);

		stop();
		runner.start('slow', 'b');
		expect(seen).toHaveLength(4);
	});

	it('cancellable: false is carried onto the record', () => {
		const stuck = gated(true, { cancellable: false });
		const runner = createRunner({ stuck: stuck.def }, { newId: ids() });
		runner.start('stuck', 'a');
		expect(runner.list()[0].cancellable).toBe(false);
	});
});
