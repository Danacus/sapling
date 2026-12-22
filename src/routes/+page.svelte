<script lang="ts">
	import { getApiKey, home } from '$lib/db';
	import { isMockForced } from '$lib/llm';
	import Icon from '$lib/ui/Icon.svelte';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';

	import Continue from './home/Continue.svelte';
	import Garden from './home/Garden.svelte';
	import Hero from './home/Hero.svelte';
	import Week from './home/Week.svelte';

	// The forced mock counts as a model, so development walks the keyed path.
	const today = load(
		() => home(getApiKey() !== undefined || isMockForced()),
		'Could not load your day.'
	);
	const language = $derived(today.data?.targetLanguage);
</script>

<svelte:head>
	<title>{language ? `Sapling · ${language}` : 'Sapling'}</title>
</svelte:head>

<main class="shell shell-broad shell-page">
	<Loaded from={today}>
		{#snippet children(screen)}
			<header>
				<div>
					<p class="eyebrow">Learning {language || 'your new language'}</p>
					<h1>Today</h1>
				</div>
				<div
					class="streak"
					class:quiet={screen.streak === 0}
					role="img"
					aria-label={`${screen.streak} day streak`}
				>
					<Icon name="leaf" />
					{screen.streak}
				</div>
			</header>

			<Hero
				recommendation={screen.recommendation}
				garden={screen.garden}
				reviewedToday={screen.reviewedToday}
				{language}
			/>

			<div class="cards" class:resuming={screen.resume.length > 0}>
				{#if screen.resume.length > 0}
					<Continue resume={screen.resume} canWriteStory={screen.canWriteStory} />
				{/if}
				<div class="state">
					<Garden garden={screen.garden} />
					<Week week={screen.week} reviewedToday={screen.reviewedToday} />
				</div>
			</div>
		{/snippet}
	</Loaded>
</main>

<style>
	header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 1rem;
	}

	h1 {
		margin: 0;
		font-size: clamp(2.2rem, 9vw, 3.5rem);
		line-height: 1;
	}

	.streak {
		display: flex;
		align-items: center;
		gap: 0.3rem;
		min-height: 2.5rem;
		padding: 0 0.9rem 0 0.7rem;
		border-radius: 999px;
		background: var(--warn-soft);
		color: var(--text);
		font-family: var(--font-display);
		font-size: 1.15rem;
		font-weight: 800;
	}

	.quiet {
		background: var(--surface-alt);
		color: var(--text-muted);
	}

	.cards,
	.state {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-items: start;
		gap: var(--gap);
	}

	.cards :global(.card) {
		max-width: none;
	}

	@media (min-width: 48rem) {
		.shell-page {
			padding-block: 3rem 5rem;
		}

		.cards.resuming {
			grid-template-columns: minmax(0, 3fr) minmax(18rem, 2fr);
		}

		.cards:not(.resuming) .state {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
</style>
