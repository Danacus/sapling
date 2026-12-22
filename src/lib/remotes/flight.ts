/**
 * One run at a time, and no trigger lost: a call during a run queues one more
 * behind it, which sees what the first could not, and later calls join that one.
 */
export function singleFlight<A extends unknown[], T>(
	job: (...args: A) => Promise<T>
): (...args: A) => Promise<T> {
	let running: Promise<T> | undefined;
	let queued: Promise<T> | undefined;

	function start(args: A): Promise<T> {
		queued = undefined;
		const run = job(...args).finally(() => {
			if (running === run) running = undefined;
		});
		running = run;
		return run;
	}

	return (...args: A) => {
		if (queued) return queued;
		if (!running) return start(args);
		const next = () => start(args);
		queued = running.then(next, next);
		return queued;
	};
}
