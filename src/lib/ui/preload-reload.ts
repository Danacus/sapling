/**
 * A tab left open across a deploy reloads when a chunk is gone, once: the flag is cleared only
 * by the next navigation after landing, so a chunk that always fails cannot loop.
 */

export interface GuardStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
	removeItem(key: string): void;
}

interface Navigated {
	type: string;
}

/** Survives the reload it is written for, and nothing beyond this tab. */
const KEY = 'll.reloadedForPreloadError';

/** The initial load — including the one a reload lands on. Never re-arms. */
const ENTER = 'enter';

interface PreloadReloadGuard {
	onPreloadError(error: unknown): void;
	/** A navigation finished. Re-arms the reload, unless it was the landing. */
	onNavigated(navigation: Navigated): void;
}

export function preloadReloadGuard(host: {
	storage: GuardStorage;
	reload: () => void;
	log: (message: string) => void;
}): PreloadReloadGuard {
	return {
		onPreloadError(error) {
			host.log(`vite:preloadError — ${messageOf(error)}`);
			if (host.storage.getItem(KEY)) return;
			host.storage.setItem(KEY, '1');
			host.reload();
		},
		onNavigated(navigation) {
			if (navigation.type === ENTER) return;
			host.storage.removeItem(KEY);
		}
	};
}

/** The event's payload is the loader's `Error`, whose message carries the URL. */
function messageOf(error: unknown): string {
	if (error instanceof Error) return error.message;
	return typeof error === 'string' ? error : String(error);
}
