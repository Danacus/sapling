/**
 * The wasm core on the window thread, for the model calls and challenge decisions. The root
 * layout awaits it, so the synchronous challenge calls can assume it.
 */

import init from './wasm/sapling_core';
import wasmUrl from './wasm/sapling_core_bg.wasm?url';

let ready: Promise<unknown> | undefined;

export function loadWindowCore(): Promise<unknown> {
	ready ??= init({ module_or_path: wasmUrl });
	return ready;
}
