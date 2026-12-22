export type TaskStatus = 'queued' | 'running' | 'done' | 'failed' | 'cancelled';

export interface TaskStep {
	id: string;
	label: string;
	startedAt: number;
	endedAt?: number;
}

export interface TaskProgress {
	done: number;
	total: number;
	unit?: string;
}

/** What the tray and the pages see of a task. */
export interface TaskRecord<K extends string = string> {
	id: string;
	kind: K;
	title: string;
	status: TaskStatus;
	steps: TaskStep[];
	progress?: TaskProgress;
	startedAt?: number;
	finishedAt?: number;
	error?: string;
	summary?: string;
	/** False when cancelling only stops the watching. */
	cancellable: boolean;
}

export interface TaskContext {
	signal: AbortSignal;
	step(id: string, label: string): void;
	progress(done: number, total: number, unit?: string): void;
}

/** One kind of job: a module in `./kinds/` and one line in the registry. */
export interface TaskKindDef<I, R> {
	title(input: I): string;
	/** Throws to fail; an `AbortError` is a cancellation. Retry runs it again with the same input. */
	run(input: I, ctx: TaskContext): Promise<R>;
	summary(result: R): string;
	/** One at a time, later ones queued. Different kinds always run side by side. */
	serial: boolean;
	/** `false` when the work ignores the signal. */
	cancellable?: boolean;
}
