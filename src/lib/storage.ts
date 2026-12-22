/** `localStorage`, which node lacks and a private window or a full disk makes throw. */
export function readKey(key: string): string | undefined {
	try {
		return localStorage.getItem(key) ?? undefined;
	} catch {
		return undefined;
	}
}

/** Best effort; `undefined` removes the key. */
export function writeKey(key: string, value: string | undefined): void {
	try {
		if (value === undefined) localStorage.removeItem(key);
		else localStorage.setItem(key, value);
	} catch {
		// What was asked for holds until the page closes, or not at all.
	}
}

export function readRecord(key: string): Record<string, unknown> | undefined {
	try {
		const parsed: unknown = JSON.parse(readKey(key) ?? 'null');
		return typeof parsed === 'object' && parsed !== null
			? (parsed as Record<string, unknown>)
			: undefined;
	} catch {
		return undefined;
	}
}

/** One stored choice: anything off the list reads as the fallback and is never written. */
export function storedChoice<T extends string>(
	key: string,
	allowed: readonly T[],
	fallback: () => T
): { get: () => T; set: (value: T) => void } {
	return {
		get: () => allowed.find((value) => value === readKey(key)) ?? fallback(),
		set(value) {
			if (allowed.includes(value)) writeKey(key, value);
		}
	};
}
