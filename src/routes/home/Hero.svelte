<script lang="ts">
	import type { Recommendation } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';

	let {
		recommendation,
		reviewedToday,
		language
	}: {
		recommendation: Recommendation;
		reviewedToday: number;
		language: string | undefined;
	} = $props();

	interface Pitch {
		kicker: string;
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
					kicker: 'Start your garden',
					title: 'Add a model key to generate your first words',
					copy: 'Sapling writes words, lessons and conversations through OpenRouter with your own key. Without one you can still import a text and read it.',
					label: 'Add a key in Settings',
					href: '/settings#settings-api-key',
					secondary: { label: 'or import a text', href: '/read?tab=text' }
				};
			case 'plantWords':
				return {
					kicker: 'Start your garden',
					title: `Plant your first ${language || 'new'} words`,
					copy: 'Tap the words you already recognise, or start from a topic. The ones you keep will return here for practice.',
					label: 'Check what you know',
					href: '/explore/check'
				};
			case 'review':
				return {
					kicker: 'Ready to tend',
					title: `${recommendation.cards} to review`,
					copy: reviewedToday
						? `You have already reviewed ${reviewed} today. These are ready for another look.`
						: 'A few flashcards keep your words from fading, and bring in new ones.',
					label: 'Review now',
					href: '/review'
				};
			case 'practise':
				return {
					kicker: 'All reviewed',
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
					kicker: 'All tended',
					title: 'Your garden is caught up',
					copy: 'Nothing needs review right now. This is a good moment to encounter something new.',
					label: 'Explore something new',
					href: '/explore'
				};
		}
	});
</script>

<section class="ll-rise" style:animation-delay="70ms">
	<span class="sprout"><Icon name="leaf" size="100%" /></span>
	<div class="copy">
		<p class="eyebrow">{pitch.kicker}</p>
		<h2>{pitch.title}</h2>
		<p>{pitch.copy}</p>
	</div>
	<a class="btn btn-primary" href={pitch.href}>{pitch.label} <Icon name="arrow" /></a>
	{#if pitch.secondary}
		<a class="secondary" href={pitch.secondary.href}>{pitch.secondary.label}</a>
	{/if}
</section>

<style>
	section {
		position: relative;
		isolation: isolate;
		display: grid;
		gap: 1.5rem;
		min-height: 22rem;
		overflow: hidden;
		padding: clamp(1.5rem, 5vw, 3.25rem);
		border: 1px solid color-mix(in srgb, var(--primary) 30%, var(--border));
		border-radius: calc(var(--radius-lg) + 4px);
		background: linear-gradient(
			140deg,
			color-mix(in srgb, var(--primary-soft) 82%, var(--surface)),
			var(--surface) 66%
		);
		box-shadow: var(--shadow);
	}

	section::after {
		content: '';
		position: absolute;
		z-index: -1;
		right: -8rem;
		bottom: -12rem;
		width: 25rem;
		height: 25rem;
		border: 1px dashed color-mix(in srgb, var(--primary) 24%, transparent);
		border-radius: 50%;
	}

	.sprout {
		position: absolute;
		z-index: -1;
		right: clamp(-2rem, 8vw - 4rem, 6rem);
		bottom: -1.5rem;
		width: clamp(10rem, 25vw, 15rem);
		height: clamp(10rem, 25vw, 15rem);
		color: color-mix(in srgb, var(--primary) 16%, transparent);
	}

	.sprout :global(.ico) {
		stroke-width: 1;
	}

	.copy {
		max-width: 32rem;
		align-self: end;
	}

	h2 {
		margin: 0.25rem 0 0.75rem;
		font-size: clamp(2rem, 7vw, 3.35rem);
		line-height: 1.04;
		text-wrap: balance;
	}

	.copy > p:last-child {
		margin: 0;
		color: var(--text-muted);
		font-size: clamp(0.98rem, 2vw, 1.08rem);
		line-height: 1.55;
		text-wrap: balance;
	}

	.btn {
		place-self: end start;
		text-decoration: none;
	}

	.secondary {
		justify-self: start;
		margin-top: -0.75rem;
		color: var(--text-muted);
		font-size: 0.92rem;
	}

	@media (min-width: 48rem) {
		section {
			grid-template-columns: minmax(0, 1fr) auto;
			align-items: end;
		}

		.btn {
			justify-self: end;
		}

		.secondary {
			grid-column: 2;
			justify-self: end;
		}
	}
</style>
