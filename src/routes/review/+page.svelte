<script lang="ts">
	import { reviewDecks } from '$lib/db';
	import type { Deck } from '$lib/types';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import Counts from './Counts.svelte';

	const decks = load(reviewDecks, 'Could not open Review.');

	const DECKS: Record<Deck, { title: string; copy: string; href: string; options?: string }> = {
		words: {
			title: 'Words',
			copy: 'Read, recall and hear your words.',
			href: '/review/words',
			options: '/review/options'
		},
		writing: {
			title: 'Writing',
			copy: 'Write the characters of words you know, stroke by stroke.',
			href: '/write'
		}
	};
</script>

<svelte:head>
	<title>Sapling · Review</title>
</svelte:head>

<main class="shell shell-wide shell-page">
	<PageHeader title="Review" />
	<p class="lead">
		Flashcards for the words in your garden. What you learn here, practice puts to use.
	</p>

	<Loaded from={decks}>
		{#snippet children(list)}
			<div class="decks">
				{#each list as deck (deck.deck)}
					{@const { title, copy, href, options } = DECKS[deck.deck]}
					<section class="card">
						<h2><a {href}>{title}</a></h2>
						<p>{copy}</p>
						<div class="foot">
							<Counts {deck} />
							{#if options}
								<a class="btn btn-ghost btn-small options" href={options}>Options</a>
							{/if}
						</div>
					</section>
				{/each}
			</div>
		{/snippet}
	</Loaded>
</main>

<style>
	.lead {
		max-width: var(--measure);
		margin: 0;
	}

	.decks {
		position: relative;
		isolation: isolate;
		display: grid;
		gap: var(--gap);
	}

	section {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		max-width: none;
		margin-bottom: 1rem;
		transition: translate 0.25s var(--ease-out);
	}

	/* The rest of the deck, under the card on top. */
	section::before,
	section::after {
		content: '';
		position: absolute;
		z-index: -1;
		inset: 0;
		border: 1px solid var(--border);
		border-radius: inherit;
		background: var(--surface);
		transition: translate 0.3s var(--ease-spring);
	}

	section::before {
		translate: 0 0.5rem;
		scale: 0.965 1;
	}

	section::after {
		z-index: -2;
		translate: 0 1rem;
		scale: 0.93 1;
		background: var(--surface-alt);
	}

	section:hover {
		translate: 0 -0.35rem;
	}

	section:hover::before {
		translate: 0 0.75rem;
	}

	section:hover::after {
		translate: 0 1.5rem;
	}

	h2,
	section > p {
		margin: 0;
	}

	h2 {
		font-size: 1.8rem;
	}

	h2 a {
		color: inherit;
		font-weight: inherit;
		text-decoration: none;
	}

	h2 a::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: var(--radius-lg);
	}

	.foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		min-height: 2.2rem;
		margin-top: auto;
	}

	.options {
		position: relative;
		z-index: 1;
		text-decoration: none;
	}

	@media (min-width: 48rem) {
		.decks {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
</style>
