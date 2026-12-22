<!-- The words as a garden: a fence under the sky, and a bed for each stage of growing. -->
<script lang="ts">
	import type { KnowledgeItem } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
	import Meadow from '$lib/ui/Meadow.svelte';
	import type { Romanizer } from '$lib/romanize';
	import { BEDS, bedsOf } from '$lib/words/plot';
	import type { WordRow } from '$lib/words/view';

	import Bed from './Bed.svelte';
	import PlantSheet from './PlantSheet.svelte';

	let {
		all,
		rows,
		filtered,
		now,
		language,
		romanizer,
		onchanged,
		onforgotten
	}: {
		all: WordRow[];
		/** The rows of `all` that the search and the filter leave standing. */
		rows: WordRow[];
		filtered: boolean;
		now: number;
		language: string | undefined;
		romanizer: Romanizer | null;
		onchanged: (item: KnowledgeItem) => void;
		onforgotten: (id: string) => void;
	} = $props();

	const BARE = { new: 0, young: 0, solid: 0 };

	let picked = $state<string>();

	const beds = $derived(bedsOf(rows));
	const standing = $derived(BEDS.filter(({ stage }) => !filtered || beds[stage].length > 0));
	const thirsty = $derived(all.filter((row) => row.due).length);
	const open = $derived(all.find((row) => row.item.id === picked));
</script>

<div class="garden scenery">
	<div class="sky">
		<Meadow garden={BARE} />
		<i class="butterfly" aria-hidden="true"></i>
		<div class="board">
			{#if thirsty > 0}
				<p><strong>{thirsty}</strong> {thirsty === 1 ? 'word is' : 'words are'} thirsty</p>
				<a class="btn btn-small" href="/review">Review <Icon name="arrow" size="1rem" /></a>
			{:else}
				<p>Everything is watered</p>
			{/if}
		</div>
		<div class="fence" aria-hidden="true"></div>
	</div>

	<div class="beds">
		{#each standing as { stage, label, empty } (stage)}
			<Bed {stage} {label} {empty} rows={beds[stage]} {language} onpick={(id) => (picked = id)} />
		{/each}
	</div>
</div>

{#if open}
	<PlantSheet
		row={open}
		{now}
		{language}
		{romanizer}
		onclose={() => (picked = undefined)}
		{onchanged}
		{onforgotten}
	/>
{/if}

<style>
	.garden {
		overflow: hidden;
		border-radius: var(--radius-lg);
		background: var(--hill-2);
	}

	.sky {
		--orb: 8%;
		--land: 62%;
		position: relative;
		isolation: isolate;
		display: flex;
		align-items: flex-start;
		height: 12.5rem;
		padding: 1.1rem;
	}

	.sky :global(.meadow) {
		border-radius: 0;
	}

	.board {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.9rem;
		max-width: 13rem;
		padding: 0.6rem 0.9rem;
		border-radius: var(--radius-sm);
		background: var(--wood);
		color: var(--wood-ink);
	}

	.board p {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.1rem;
		font-weight: 700;
	}

	/* Pickets, and the two rails that hold them. */
	.fence {
		position: absolute;
		inset: auto 0 0;
		height: 3.4rem;
		background:
			linear-gradient(var(--picket) 0 0) 0 1.15rem / 100% 0.4rem no-repeat,
			linear-gradient(var(--picket) 0 0) 0 2.35rem / 100% 0.4rem no-repeat;
	}

	.fence::before {
		content: '';
		position: absolute;
		inset: 0;
		background: var(--picket);
		mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 28 54'%3E%3Cpath d='M7 54V10l7-9 7 9v44z'/%3E%3C/svg%3E")
			0 0 / auto 100% repeat-x;
	}

	.beds {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 1.4rem;
		padding: 1.2rem 0.75rem 1.1rem;
	}

	/* Two leaves for wings, beating as it wanders. */
	.butterfly {
		position: absolute;
		bottom: 4.6rem;
		left: 30%;
		width: 0;
		height: 0;
		animation: wander 26s ease-in-out infinite;
	}

	.butterfly::before,
	.butterfly::after {
		content: '';
		position: absolute;
		bottom: 0;
		width: 0.95rem;
		height: 1.05rem;
		background: var(--accent);
		animation: beat 0.36s ease-in-out infinite alternate;
	}

	.butterfly::before {
		right: 0;
		border-radius: 70% 40% 10% 40%;
		transform-origin: 100% 50%;
	}

	.butterfly::after {
		left: 0;
		border-radius: 40% 70% 40% 10%;
		transform-origin: 0 50%;
	}

	@keyframes beat {
		to {
			transform: scaleX(0.35);
		}
	}

	@keyframes wander {
		0%,
		100% {
			translate: 0 0;
		}
		20% {
			translate: 22cqw -2.4rem;
		}
		45% {
			translate: 38cqw 0.4rem;
		}
		70% {
			translate: 12cqw -1.6rem;
		}
	}

	/* The fireflies have the night. */
	:global(html[data-theme='dark']) .butterfly {
		display: none;
	}

	@media (min-width: 48rem) {
		.board {
			max-width: none;
		}

		.beds {
			grid-template-columns: repeat(2, minmax(0, 1fr));
			gap: 1.8rem 1.4rem;
			padding: 1.5rem 1.5rem 1.6rem;
		}

		.beds > :global(:first-child),
		.beds > :global(:last-child:nth-child(2)) {
			grid-column: 1 / -1;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.butterfly,
		.butterfly::before,
		.butterfly::after {
			animation: none;
		}
	}
</style>
