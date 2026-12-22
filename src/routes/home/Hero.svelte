<script lang="ts">
	import type { Garden, Recommendation } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
	import Meadow from '$lib/ui/Meadow.svelte';

	let {
		recommendation,
		garden,
		reviewedToday,
		language
	}: {
		recommendation: Recommendation;
		garden: Garden;
		reviewedToday: number;
		language: string | undefined;
	} = $props();

	interface Pitch {
		title: string;
		copy: string;
		label: string;
		href: string;
		secondary?: { label: string; href: string };
	}

	const reviewed = $derived(`${reviewedToday} card${reviewedToday === 1 ? '' : 's'}`);

	const pitch = $derived.by((): Pitch => {
		switch (recommendation.kind) {
			case 'addKey':
				return {
					title: 'Add a model key to generate your first words',
					copy: 'Sapling writes words, lessons and conversations through OpenRouter with your own key. Without one you can still import a text and read it.',
					label: 'Add a key in Settings',
					href: '/settings#settings-api-key',
					secondary: { label: 'or import a text', href: '/read?tab=text' }
				};
			case 'plantWords':
				return {
					title: `Plant your first ${language || 'new'} words`,
					copy: 'Tap the words you already recognise, or start from a topic. The ones you keep will return here for practice.',
					label: 'Check what you know',
					href: '/explore/check'
				};
			case 'review':
				return {
					title: `${recommendation.cards} to review`,
					copy: reviewedToday
						? `You have already reviewed ${reviewed} today. These are ready for another look.`
						: 'A few flashcards keep your words from fading, and bring in new ones.',
					label: 'Review now',
					href: '/review'
				};
			case 'practise':
				return {
					title: 'Put your words to use',
					copy: reviewedToday
						? `${reviewed} reviewed today. Practice uses them in sentences.`
						: 'Nothing to review right now. Practice uses the words you have learnt in sentences.',
					label: 'Practise',
					href: '/learn',
					secondary: { label: 'or explore something new', href: '/explore' }
				};
			case 'explore':
				return {
					title: 'Your garden is caught up',
					copy: 'Nothing needs review right now. This is a good moment to encounter something new.',
					label: 'Explore something new',
					href: '/explore'
				};
		}
	});
</script>

<section>
	<Meadow {garden} clear={0.46} />
	<div class="copy">
		<h2>{pitch.title}</h2>
		<p>{pitch.copy}</p>
		<a class="btn btn-primary" href={pitch.href}>{pitch.label} <Icon name="arrow" /></a>
		{#if pitch.secondary}
			<a class="secondary" href={pitch.secondary.href}>{pitch.secondary.label}</a>
		{/if}
	</div>
</section>

<style>
	section {
		--land: 15rem;
		--orb: calc(100% - 17.5rem);
		position: relative;
		isolation: isolate;
		display: flex;
		overflow: hidden;
		padding: 1.5rem 1.5rem 16rem;
		border-radius: calc(var(--radius-lg) + 6px);
	}

	.copy {
		display: flex;
		max-width: 25rem;
		height: fit-content;
		flex-direction: column;
		align-items: flex-start;
		/* The empty part of the box must not keep the pointer from the plants. */
		pointer-events: none;
	}

	.copy a {
		pointer-events: auto;
	}

	h2 {
		margin: 0;
		font-size: clamp(2rem, 10vw, 3.6rem);
		font-weight: 800;
		line-height: 0.98;
		letter-spacing: -0.035em;
	}

	p {
		margin: 0.8rem 0 1.3rem;
		font-size: 1.05rem;
		line-height: 1.45;
		text-wrap: pretty;
	}

	.btn {
		padding: 0.95rem 1.5rem;
		font-size: 1.05rem;
		text-decoration: none;
	}

	.secondary {
		margin-top: 0.9rem;
		color: var(--text);
		font-size: 0.95rem;
	}

	@media (min-width: 48rem) {
		section {
			--land: 66%;
			--orb: 9%;
			min-height: 27rem;
			padding: 2.75rem;
		}
	}
</style>
