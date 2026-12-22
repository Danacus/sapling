import { newUuid } from '$lib/device';
import { errorMessage } from '$lib/errors';

import type { TaskContext, TaskKindDef, TaskRecord, TaskStep } from './types';

export const MAX_KEPT_TASKS = 20;

type TaskDefs = Record<string, TaskKindDef<never, unknown>>;

// A def is contravariant in its input, so the concrete types are projected back out.
export type InputOf<D> = D extends { run(input: infer I, ctx: TaskContext): Promise<unknown> }
	? I
	: never;
export type ResultOf<D> = D extends { run(input: never, ctx: TaskContext): Promise<infer R> }
	? R
	: never;

export function isBusy(task: TaskRecord | undefined): boolean {
	return task?.status === 'queued' || task?.status === 'running';
}

function closeSteps(steps: readonly TaskStep[], at: number): TaskStep[] {
	return steps.map((step) => (step.endedAt === undefined ? { ...step, endedAt: at } : step));
}

/** One lifecycle for every long job, in memory: a reload forgets them all. */
export function createRunner<Defs extends TaskDefs>(
	defs: Defs,
	{ now = Date.now, newId = newUuid, maxKept = MAX_KEPT_TASKS } = {}
) {
	type Kind = keyof Defs & string;
	type Record = TaskRecord<Kind>;

	/** One run. A retry makes a new one, so a cancelled run still going finds itself replaced. */
	interface Job {
		def: TaskKindDef<unknown, unknown>;
		input: unknown;
		onDone?: (result: unknown) => void;
		controller: AbortController;
	}

	let tasks: Record[] = [];
	const jobs = new Map<string, Job>();
	const listeners = new Set<(tasks: Record[]) => void>();

	const get = (id: string) => tasks.find((task) => task.id === id);

	function update(id: string, patch: Partial<Record>): void {
		tasks = tasks.map((task) => (task.id === id ? { ...task, ...patch } : task));
	}

	function drop(id: string): void {
		tasks = tasks.filter((task) => task.id !== id);
		jobs.delete(id);
	}

	function notify(): void {
		for (const listener of listeners) listener(tasks);
	}

	function runWaiting(): void {
		for (const { id, kind, status } of tasks) {
			const job = jobs.get(id);
			if (!job || status !== 'queued') continue;
			const taken = tasks.some((task) => task.kind === kind && task.status === 'running');
			if (!job.def.serial || !taken) void execute(id, job);
		}
	}

	function settle(id: string, patch: Partial<Record>): void {
		const at = now();
		update(id, { ...patch, finishedAt: at, steps: closeSteps(get(id)?.steps ?? [], at) });
		runWaiting();
		const settled = tasks.filter((task) => !isBusy(task));
		for (const { id } of settled.slice(0, Math.max(0, settled.length - maxKept))) drop(id);
		notify();
	}

	async function execute(id: string, job: Job): Promise<void> {
		const { def, input, controller } = job;
		const live = () => jobs.get(id) === job && get(id)?.status === 'running';
		const report = (patch: () => Partial<Record>) => {
			if (!live()) return;
			update(id, patch());
			notify();
		};

		update(id, { status: 'running', startedAt: now() });
		try {
			const result = await def.run(input, {
				signal: controller.signal,
				step: (stepId, label) =>
					report(() => {
						const at = now();
						const steps = closeSteps(get(id)?.steps ?? [], at);
						return { steps: [...steps, { id: stepId, label, startedAt: at }] };
					}),
				progress: (done, total, unit) =>
					report(() => ({ progress: { done, total, ...(unit === undefined ? {} : { unit }) } }))
			});
			if (!live()) return;
			settle(id, { status: 'done', summary: def.summary(result) });
			job.onDone?.(result);
		} catch (cause) {
			if (!live()) return;
			if (cause instanceof Error && cause.name === 'AbortError')
				settle(id, { status: 'cancelled' });
			else settle(id, { status: 'failed', error: errorMessage(cause, 'Something went wrong.') });
		}
	}

	function enqueue(id: string, kind: Kind, job: Job): void {
		jobs.set(id, job);
		const record: Record = {
			id,
			kind,
			title: job.def.title(job.input),
			status: 'queued',
			steps: [],
			cancellable: job.def.cancellable ?? true
		};
		tasks = [...tasks.filter((task) => task.id !== id), record];
		runWaiting();
		notify();
	}

	return {
		/** Answers the task's id. `onDone` gets its result, also when it took a Retry. */
		start<K extends Kind>(
			kind: K,
			input: InputOf<Defs[K]>,
			onDone?: (result: ResultOf<Defs[K]>) => void
		): string {
			const id = newId();
			enqueue(id, kind, {
				def: defs[kind] as TaskKindDef<unknown, unknown>,
				input,
				onDone: onDone as Job['onDone'],
				controller: new AbortController()
			});
			return id;
		},

		/** Settles the task now, whatever its work does with the signal. */
		cancel(id: string): void {
			const task = get(id);
			if (!isBusy(task)) return;
			jobs.get(id)?.controller.abort(new DOMException('The task was cancelled.', 'AbortError'));
			settle(id, { status: 'cancelled' });
		},

		/** Runs a failed or cancelled task again, as the same task. */
		retry(id: string): void {
			const task = get(id);
			const job = jobs.get(id);
			if (!task || !job || isBusy(task) || task.status === 'done') return;
			enqueue(id, task.kind, { ...job, controller: new AbortController() });
		},

		dismiss(id: string): void {
			if (isBusy(get(id))) return;
			drop(id);
			notify();
		},

		list: (): Record[] => tasks,

		subscribe(listener: (tasks: Record[]) => void): () => void {
			listeners.add(listener);
			return () => listeners.delete(listener);
		}
	};
}
