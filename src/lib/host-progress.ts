import { listen } from '@tauri-apps/api/event';

/** One tick of a model download, per file. */
export interface DownloadProgress {
	file: string;
	loaded: number;
	total: number;
}

/** Runs `job` with the host's `event` reported meanwhile. Subscribes first, or the first ticks are lost. */
export async function withHostProgress<P, T>(
	event: string,
	onProgress: ((progress: P) => void) | undefined,
	job: () => Promise<T>
): Promise<T> {
	if (!onProgress) return job();
	const unlisten = await listen<P>(event, ({ payload }) => onProgress(payload));
	try {
		return await job();
	} finally {
		unlisten();
	}
}
