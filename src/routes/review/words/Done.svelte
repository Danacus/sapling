<script lang="ts">
	import type { ReviewQueue } from '$lib/types';

	import { formatInterval } from '../review';

	let { queue, now }: { queue: ReviewQueue; now: number } = $props();

	const held = $derived(queue.owed - queue.due);
</script>

<section class="card ll-rise">
	{#if queue.later !== undefined}
		<h2>A card comes back in {formatInterval(queue.later, now)}</h2>
		<p>A learning step is still to come today. This page brings it when it is time.</p>
	{:else}
		<h2>Done for today</h2>
		{#if held > 0}
			<p>
				{held} more {held === 1 ? 'is' : 'are'} owed. Your daily review limit keeps
				{held === 1 ? 'it' : 'them'} for tomorrow (<a href="/review/options">options</a>).
			</p>
		{/if}
		<p>Practice uses the words you have learnt here.</p>
		<a class="btn btn-primary" href="/learn">Practise</a>
	{/if}
</section>

<style>
	section {
		max-width: none;
	}

	p {
		margin-bottom: 0.75rem;
	}
</style>
