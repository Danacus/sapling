/**
 * A YouTube video's subtitle track. The result is the raw `json3` file, which goes through
 * `importSource` like an uploaded one.
 */

import { fetchCaptions } from '$lib/media';
import type { CaptionTrack } from '$lib/media';
import { importSource } from '$lib/db';
import type { TaskKindDef } from '../types';

interface CaptionsInput extends CaptionTrack {
	videoId: string;
}

interface CaptionsResult {
	name: string;
	text: string;
	lines: number;
}

export const captionsTask = {
	serial: false,

	cancellable: false,

	title(input) {
		return `Captions · ${input.name}`;
	},

	async run(input, ctx) {
		ctx.step('fetch', 'Asking YouTube');
		const text = await fetchCaptions(input.videoId, input);

		ctx.step('read', `Reading ${input.name}`);
		const { segments } = await importSource(text);
		if (segments.length === 0) {
			throw new Error(`There is nothing readable in the ${input.name} track.`);
		}

		return { name: input.name, text, lines: segments.length };
	},

	summary(result) {
		const lines = result.lines;
		return `${lines} line${lines === 1 ? '' : 's'} from ${result.name}`;
	}
} satisfies TaskKindDef<CaptionsInput, CaptionsResult>;
