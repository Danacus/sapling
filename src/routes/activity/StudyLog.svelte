<script lang="ts">
	import type { ActivityDay } from '$lib/types';
	import CardHead from '$lib/ui/CardHead.svelte';

	import { STUDY_MODES, studyAmount } from './calendar';

	let { title, day }: { title: string; day: ActivityDay | undefined } = $props();

	const clock = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' });
</script>

<section class="card ll-rise" style:animation-delay="150ms" aria-live="polite">
	<CardHead eyebrow="Study log" {title}>
		{#if day?.minutes}<p class="total">{day.minutes} min studied</p>{/if}
	</CardHead>
	{#if day?.sessions.length}
		<ol>
			{#each day.sessions as session (session.id)}
				<li class={session.mode}>
					<time datetime={new Date(session.at).toISOString()}>{clock.format(session.at)}</time>
					<span>{STUDY_MODES[session.mode]}</span>
					<strong>{studyAmount(session)}</strong>
				</li>
			{/each}
		</ol>
	{:else}
		<p class="hint">No study time recorded on this day.</p>
	{/if}
</section>

<style>
	.total {
		margin: 0;
		color: var(--primary-strong);
		font-weight: 700;
	}

	ol {
		display: grid;
		gap: 0.35rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: baseline;
		gap: 0.75rem;
		padding: 0.55rem 0.75rem;
		border-left: 3px solid var(--border-strong);
		border-radius: var(--radius-sm);
		background: var(--surface-alt);
		font-variant-numeric: tabular-nums;
	}

	.input {
		border-left-color: var(--primary);
	}

	.output {
		border-left-color: var(--amber);
	}

	time {
		color: var(--text-muted);
	}
</style>
