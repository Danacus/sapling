/** `read-generate`: a text written out of the learner's own words, into the library. */

import { writeText } from '$lib/llm';
import type { ReadingStyle, WrittenText } from '$lib/llm';
import type { TaskKindDef } from '../types';

interface ReadGenerateInput {
	topic?: string;
	style: ReadingStyle;
}

export const readGenerateTask = {
	serial: true,

	title({ style, topic }) {
		if (style === 'micro-story') {
			return topic ? `Writing a story: “${topic}”` : 'Writing a micro-story';
		}
		return topic ? `Writing “${topic}”` : 'Writing a text';
	},

	run(input, ctx) {
		return writeText(input, {
			signal: ctx.signal,
			onProgress: (step) => ctx.step(step.id, step.label)
		});
	},

	summary(result) {
		return `“${result.title}” is in your library`;
	}
} satisfies TaskKindDef<ReadGenerateInput, WrittenText>;
