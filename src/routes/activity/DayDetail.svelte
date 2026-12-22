<script lang="ts">
	import type { ActivityDay } from '$lib/types';

	import { percent } from './calendar';

	let { title, day }: { title: string; day: ActivityDay | undefined } = $props();

	const counts = $derived(day?.total ? day : undefined);
	const verdicts = $derived(
		counts
			? [
					{ label: 'correct', count: counts.correct, color: 'var(--primary)' },
					{ label: 'almost', count: counts.almost, color: 'var(--amber)' },
					{ label: 'wrong', count: counts.wrong, color: 'var(--danger)' }
				]
			: []
	);
</script>

<aside aria-live="polite">
	<h3>{title}</h3>
	{#if !counts}
		<p class="quiet">A quiet day in the garden.</p>
	{:else}
		{#if counts.answers > 0}
			<p class="score">
				<strong>{counts.answers}</strong> answer{counts.answers === 1 ? '' : 's'}
				<em>{percent(counts.correct + counts.almost, counts.answers)}% right</em>
			</p>
			<div
				class="verdicts"
				role="img"
				aria-label={verdicts.map(({ label, count }) => `${count} ${label}`).join(', ')}
			>
				{#each verdicts as { label, count, color } (label)}
					{#if count > 0}<span style:flex-grow={count} style:background={color}></span>{/if}
				{/each}
			</div>
		{/if}
		<dl>
			<div>
				<dt class="caps">Reviewed</dt>
				<dd>{counts.reviewed}</dd>
			</div>
			<div>
				<dt class="caps">Looked up</dt>
				<dd>{counts.lookups}</dd>
			</div>
			<div>
				<dt class="caps">Added</dt>
				<dd>{counts.added}</dd>
			</div>
		</dl>
	{/if}
</aside>

<style>
	aside {
		padding: 1rem;
		border-radius: var(--radius);
		background: var(--surface-alt);
	}

	h3 {
		margin-bottom: 1rem;
		font-size: 1.25rem;
	}

	.quiet {
		margin: 0;
		color: var(--text-muted);
	}

	.score {
		display: flex;
		align-items: baseline;
		gap: 0.4rem;
		margin: 0;
		color: var(--text-muted);
	}

	.score strong {
		color: var(--text);
		font-family: var(--font-display);
		font-size: 2.1rem;
		line-height: 1;
	}

	.score em {
		margin-left: auto;
		color: var(--primary-strong);
		font-size: 0.78rem;
		font-style: normal;
		font-weight: 700;
	}

	.verdicts {
		display: flex;
		gap: 2px;
		height: 0.45rem;
		margin: 0.55rem 0 1rem;
		overflow: hidden;
		border-radius: 999px;
	}

	.verdicts span {
		min-width: 3px;
	}

	dl {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 0.4rem;
		margin: 0;
	}

	dl div {
		padding: 0.55rem 0.2rem;
		border-radius: var(--radius-sm);
		background: var(--surface);
		text-align: center;
	}

	dt {
		font-size: 0.6rem;
		letter-spacing: 0.04em;
	}

	dd {
		margin: 0.05rem 0 0;
		font-family: var(--font-display);
		font-size: 1.25rem;
		font-weight: 700;
	}
</style>
