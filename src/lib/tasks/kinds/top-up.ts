/**
 * `top-up`: writes challenges for the words practice is about to need. Serial,
 * because the core holds one refill at a time.
 */

import { getReasoningEffort, getRequestItems } from '$lib/db';
import { topUp } from '$lib/llm';
import type { TopUpResult } from '$lib/llm';
import type { TaskKindDef } from '../types';

export const topUpTask = {
	serial: true,

	title() {
		return 'New lesson';
	},

	async run(_input, ctx) {
		const reasoningEffort = getReasoningEffort();
		return topUp(
			{
				itemsPerRequest: getRequestItems(),
				...(reasoningEffort === 'default' ? {} : { reasoningEffort })
			},
			{ signal: ctx.signal, onProgress: (step) => ctx.step(step.id, step.label) }
		);
	},

	summary({ added, failedRequests }) {
		const landed = `${added} challenge${added === 1 ? '' : 's'} added`;
		if (failedRequests === 0) return landed;
		return `${landed} — ${failedRequests} request${failedRequests === 1 ? '' : 's'} failed`;
	}
} satisfies TaskKindDef<undefined, TopUpResult>;
