<script lang="ts">
	import type { Maturity } from '$lib/challenges/serve';
	import type { WordRow } from '$lib/words/view';

	import WordPlant from './WordPlant.svelte';

	let {
		stage,
		label,
		empty,
		rows,
		language,
		onpick
	}: {
		stage: Maturity;
		label: string;
		/** What an empty bed says. */
		empty: string;
		rows: WordRow[];
		language: string | undefined;
		onpick: (id: string) => void;
	} = $props();

	/** A bed of thousands is drawn a stretch at a time. */
	const FIRST = 36;
	const MORE = 120;

	let shown = $state(FIRST);
	const hidden = $derived(Math.max(0, rows.length - shown));
</script>

<section class={stage} aria-label={label}>
	<h2>{label} <span>{rows.length}</span></h2>
	<div class="soil">
		{#if rows.length === 0}
			<p>{empty}</p>
		{:else}
			<ul>
				{#each rows.slice(0, shown) as row, index (row.item.id)}
					<WordPlant {row} {stage} {language} index={index % MORE} {onpick} />
				{/each}
			</ul>
		{/if}
		{#if hidden > 0}
			<button type="button" class="btn btn-small" onclick={() => (shown += MORE)}>
				Show {Math.min(hidden, MORE)} more
			</button>
		{/if}
	</div>
</section>

<style>
	section {
		--row: 8.4rem;
		--scale: 0.86rem;
		--drop: 5.2rem;
		min-width: 0;
	}

	.young {
		--row: 7rem;
		--drop: 4.6rem;
	}

	.new {
		--row: 5.7rem;
		--drop: 3.5rem;
		--scale: 0.76rem;
	}

	/* A board on two pegs, driven in behind the bed. */
	h2 {
		position: relative;
		width: fit-content;
		margin: 0 0 0.5rem 1.1rem;
		padding: 0.2rem 0.8rem 0.25rem;
		border-radius: 6px;
		background: var(--wood);
		color: var(--wood-ink);
		font-size: 1.05rem;
	}

	h2::before,
	h2::after {
		content: '';
		position: absolute;
		top: 100%;
		left: 0.8rem;
		width: 0.35rem;
		height: 0.55rem;
		background: var(--wood);
	}

	h2::after {
		right: 0.8rem;
		left: auto;
	}

	h2 span {
		margin-left: 0.25rem;
		font-variant-numeric: tabular-nums;
		opacity: 0.8;
	}

	.soil {
		padding: 0.5rem 0.4rem 0.3rem;
		border: 0.4rem solid var(--wood);
		border-radius: var(--radius);
		background: var(--soil);
	}

	ul {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(4.5rem, 1fr));
		grid-auto-rows: var(--row);
		margin: 0;
		padding: 0;
		/* One furrow under every row, the empty places too. */
		background: linear-gradient(
				transparent calc(100% - 2.1rem),
				var(--furrow) calc(100% - 2.1rem) calc(100% - 0.35rem),
				transparent calc(100% - 0.35rem)
			)
			0 0 / 100% var(--row);
		list-style: none;
	}

	p {
		margin: 0;
		padding: 1.3rem 0.8rem 1.5rem;
		color: var(--soil-ink);
		font-size: 0.95rem;
		text-align: center;
	}

	.btn {
		display: block;
		margin: 0.6rem auto;
	}

	@media (min-width: 48rem) {
		ul {
			grid-template-columns: repeat(auto-fill, minmax(5.6rem, 1fr));
		}
	}
</style>
