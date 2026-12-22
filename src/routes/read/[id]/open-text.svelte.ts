import { page } from '$app/state';

import { getText } from '$lib/db';
import { load } from '$lib/ui/load.svelte';

import { Vocabulary } from '../vocabulary.svelte';

/** The text the URL names, `null` when it is not here, and the learner's vocabulary. */
export function openText() {
	const vocabulary = new Vocabulary();
	const text = load(async () => {
		const [found, ready] = await Promise.all([getText(page.params.id ?? ''), vocabulary.load()]);
		return ready ? (found ?? null) : undefined;
	}, 'Could not open that text.');
	return { vocabulary, text };
}
