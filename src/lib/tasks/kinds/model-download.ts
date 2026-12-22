import type { DownloadProgress } from '$lib/host-progress';

import type { TaskContext } from '../types';

function megabytes(bytes: number): number {
	return Math.round(bytes / 1e5) / 10;
}

/**
 * Runs an install behind one bar that never goes backwards. `passes` is how often its ticks
 * cross the same bytes: a host downloads, then unpacks.
 */
export async function installWithBar(
	ctx: TaskContext,
	passes: number,
	install: (onProgress: (tick: DownloadProgress) => void) => Promise<void>
): Promise<void> {
	const files = new Map<string, DownloadProgress>();
	let size = 0;

	await install((tick) => {
		files.set(tick.file, tick);
		let loaded = 0;
		let announced = 0;
		for (const entry of files.values()) {
			loaded += entry.loaded;
			announced += entry.total;
		}
		// The total is what was announced before a byte moved. An install already
		// done arrives complete on its first tick.
		if (size === 0 || loaded === 0) size = announced;
		if (size > 0) ctx.progress(megabytes(loaded / passes), megabytes(size), 'MB');
	});
}
