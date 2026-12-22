<script lang="ts">
	import type { Resume } from '$lib/types';
	import CardHead from '$lib/ui/CardHead.svelte';
	import Icon from '$lib/ui/Icon.svelte';

	let { resume, canWriteStory }: { resume: Resume[]; canWriteStory: boolean } = $props();

	const metaOf = (item: Resume) =>
		item.kind === 'conversation'
			? `${item.turns} turn${item.turns === 1 ? '' : 's'}`
			: item.recorded
				? 'Watch or read again'
				: 'Continue reading';
</script>

<section class="card ll-rise" style:animation-delay="130ms">
	<CardHead eyebrow="Pick up where you left off" title="Continue">
		<a href="/explore">All activities</a>
	</CardHead>
	{#each resume as item (`${item.kind}-${item.id}`)}
		{@const talk = item.kind === 'conversation'}
		<a class="row" href={`/${talk ? 'converse' : 'read'}/${item.id}`}>
			<span class="mark"><Icon name={talk ? 'conversation' : 'book'} /></span>
			<span class="copy">
				<strong>{item.title}</strong>
				<small>{metaOf(item)}</small>
			</span>
			<Icon name="chevron" size="1rem" />
		</a>
	{/each}
	{#if canWriteStory}
		<a class="story" href="/read?tab=write">
			Write a 2-minute micro-story from your words <Icon name="arrow" size="1rem" />
		</a>
	{/if}
</section>

<style>
	.row {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		gap: 0.8rem;
		padding: 0.9rem 0;
		color: var(--text-muted);
		font-weight: 400;
		text-decoration: none;
	}

	.row + .row {
		border-top: 1px solid var(--border);
	}

	.mark {
		display: grid;
		place-items: center;
		width: 2.5rem;
		height: 2.5rem;
		border-radius: var(--radius);
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	.copy {
		display: grid;
		gap: 0.15rem;
	}

	strong {
		overflow: hidden;
		color: var(--text);
		font-family: var(--font-display);
		font-size: 1.05rem;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.row:hover strong {
		color: var(--primary-strong);
	}

	.story {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.6rem;
		margin-top: 0.6rem;
		padding-top: 0.75rem;
		border-top: 1px dashed var(--border-strong);
		color: var(--primary-strong);
		font-size: 0.85rem;
		text-decoration: none;
	}

	.story:hover {
		text-decoration: underline;
	}
</style>
