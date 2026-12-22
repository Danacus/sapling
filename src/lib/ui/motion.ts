/** Svelte's JS transitions escape the CSS reduced-motion query, so their durations go through here. */

function prefersReducedMotion(): boolean {
	if (typeof matchMedia !== 'function') return false;
	try {
		return matchMedia('(prefers-reduced-motion: reduce)').matches;
	} catch {
		return false;
	}
}

export function motionMs(ms: number): number {
	return prefersReducedMotion() ? 0 : ms;
}
