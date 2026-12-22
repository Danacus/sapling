<script lang="ts">
	import type { SvelteSet } from 'svelte/reactivity';

	import type { NewWord } from '$lib/llm';

	let {
		words,
		selected,
		sent,
		busy,
		ontoggle
	}: {
		words: NewWord[];
		/** Indices into `words`, like `sent`. */
		selected: SvelteSet<number>;
		sent: SvelteSet<number>;
		busy: boolean;
		ontoggle: (index: number) => void;
	} = $props();
</script>

<ul class:busy>
	{#each words as word, i (i)}
		<li>
			<button
				type="button"
				class="tap tile"
				aria-pressed={selected.has(i)}
				disabled={busy || sent.has(i)}
				onclick={() => ontoggle(i)}
			>
				<span class="term">{word.term}</span>
				{#if word.romanization}<span class="rom">{word.romanization}</span>{/if}
				{#if selected.has(i)}<span class="meaning">{word.meaning}</span>{/if}
			</button>
		</li>
	{/each}
</ul>

<style>
	ul {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 0.6rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.busy {
		opacity: 0.6;
	}

	.tile {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.1rem;
		width: 100%;
		min-height: 4.5rem;
		padding: 0.7rem 0.6rem;
		text-align: center;
		overflow-wrap: anywhere;
	}

	.tile[aria-pressed='true'] {
		border-color: var(--primary);
		background: var(--primary-soft);
	}

	.tile:disabled {
		cursor: default;
	}

	.term {
		font-size: 1.1rem;
	}

	.meaning {
		margin-top: 0.2rem;
		color: var(--primary-strong);
		font-size: 0.82rem;
		font-weight: 500;
	}

	@media (min-width: 48rem) {
		ul {
			grid-template-columns: repeat(4, minmax(0, 1fr));
		}
	}

	@media (min-width: 72rem) {
		ul {
			grid-template-columns: repeat(5, minmax(0, 1fr));
		}
	}
</style>
