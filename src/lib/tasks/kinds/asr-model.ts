/**
 * The dictation model's install, always on the native host and so always two passes: down, then
 * unpacked. The host does not listen for an abort.
 */

import { preloadDictationModel } from '$lib/asr';
import { installWithBar } from './model-download';
import type { TaskKindDef } from '../types';

const INSTALL_PASSES = 2;

export const asrModelTask = {
	serial: true,
	cancellable: false,

	title() {
		return 'Dictation model download';
	},

	async run(_input: undefined, ctx) {
		await installWithBar(ctx, INSTALL_PASSES, preloadDictationModel);
	},

	summary() {
		return 'Dictation model ready';
	}
} satisfies TaskKindDef<undefined, void>;
