/** The voice model's download. Neither the worker nor the host listens for an abort. */

import { preloadVoice, voiceInstallPasses } from '$lib/tts';
import { installWithBar } from './model-download';
import type { TaskKindDef } from '../types';

export const ttsModelTask = {
	serial: true,
	cancellable: false,

	title() {
		return 'Voice model download';
	},

	async run(language: string, ctx) {
		await installWithBar(ctx, voiceInstallPasses(), (onProgress) =>
			preloadVoice(language, onProgress)
		);
	},

	summary() {
		return 'Voice model ready';
	}
} satisfies TaskKindDef<string, void>;
