<!-- One word in its bed: the plant it is, how it is doing, and its name on a tag. -->
<script lang="ts">
	import type { Maturity } from '$lib/challenges/serve';
	import Plant from '$lib/ui/Plant.svelte';
	import { plantOf } from '$lib/words/plot';
	import type { WordRow } from '$lib/words/view';

	import Snail from './Snail.svelte';

	let {
		row,
		stage,
		language,
		index,
		onpick
	}: {
		row: WordRow;
		stage: Maturity;
		language: string | undefined;
		index: number;
		onpick: (id: string) => void;
	} = $props();

	const plant = $derived(plantOf(row.item, stage, row.card.strength));
	const resting = $derived(row.card.status === 'suspended');
	const state = $derived(
		[row.due && 'due now', row.card.leech && 'leech', resting && 'suspended']
			.filter(Boolean)
			.join(', ')
	);
</script>

<li>
	<button
		type="button"
		class:thirsty={row.due}
		class:resting
		style:--late={`${Math.min(index, 24) * 22}ms`}
		aria-label={state ? `${row.item.term}, ${state}` : undefined}
		onclick={() => onpick(row.item.id)}
	>
		<span class="plant" style:--size={plant.size}>
			<span class="rooted" class:flip={plant.flip}>
				<Plant species={plant.species} ink={plant.ink} />
			</span>
		</span>
		{#if row.due}<i class="drop"></i>{/if}
		{#if row.card.leech}<span class="snail"><Snail /></span>{/if}
		<span class="tag" lang={language}>{row.item.term}</span>
	</button>
</li>

<style>
	li {
		display: flex;
		min-width: 0;
	}

	button {
		position: relative;
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: flex-end;
		min-width: 0;
		padding: 0 0.2rem 0.55rem;
		border: 0;
		border-radius: var(--radius-sm);
		background: none;
		color: inherit;
		font: inherit;
		cursor: pointer;
	}

	/* The heap of earth it stands in. */
	button::before {
		content: '';
		position: absolute;
		bottom: 1.75rem;
		left: 50%;
		width: 4rem;
		height: 1.05rem;
		border-radius: 50% 50% 0 0;
		background: var(--furrow);
		translate: -50%;
	}

	.plant {
		position: relative;
		margin-bottom: -0.15rem;
		font-size: calc(var(--size) * var(--scale));
	}

	.rooted {
		display: block;
		transform-origin: 50% 100%;
		animation: sprout 0.6s var(--ease-spring) var(--late) backwards;
	}

	.flip {
		scale: -1 1;
	}

	@keyframes sprout {
		from {
			transform: scale(0);
		}
	}

	.plant :global(svg) {
		transform-origin: 50% 100%;
		transition: transform 0.35s var(--ease-spring);
	}

	button:hover .plant :global(svg) {
		transform: scale(1.1) rotate(-3deg);
	}

	/* It hangs its head until it is reviewed. */
	.thirsty .plant :global(svg) {
		transform: rotate(13deg) scaleY(0.88);
		filter: saturate(0.62);
	}

	.resting .plant {
		opacity: 0.5;
		filter: grayscale(0.8);
	}

	.drop {
		position: absolute;
		bottom: var(--drop);
		left: calc(50% + 1.05rem);
		width: 0.95rem;
		height: 0.95rem;
		border: 1.5px solid #fff;
		border-radius: 0 50% 50% 50%;
		background: #2b9bd0;
		rotate: 45deg;
		animation: drip 2.6s ease-in-out infinite;
	}

	@keyframes drip {
		50% {
			translate: 0 0.25rem;
		}
	}

	.snail {
		position: absolute;
		bottom: 2.1rem;
		left: calc(50% + 0.6rem);
		width: 1.7rem;
	}

	.tag {
		position: relative;
		z-index: 1;
		flex: none;
		max-width: 100%;
		overflow: hidden;
		padding: 0.05rem 0.38rem 0.1rem;
		border-radius: 5px;
		background: var(--tag);
		color: var(--tag-ink);
		font-size: 0.82rem;
		font-weight: 700;
		line-height: 1.4;
		text-overflow: ellipsis;
		white-space: nowrap;
		transition: translate 0.2s var(--ease-spring);
	}

	button:hover .tag {
		translate: 0 -2px;
	}

	@media (min-width: 48rem) {
		.tag {
			padding-inline: 0.45rem;
			font-size: 0.88rem;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.rooted,
		.drop {
			animation: none;
		}

		.tag,
		.plant :global(svg) {
			transition: none;
		}
	}
</style>
