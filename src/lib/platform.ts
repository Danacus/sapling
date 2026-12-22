/**
 * Whether this is a Tauri host. One build serves every host, so this is asked at run time; keep
 * host-only code behind a dynamic import gated on it.
 */
export function inTauri(): boolean {
	return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}
