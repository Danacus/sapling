<!--
  The Words deck, one card at a time: front, answer, grade. Space turns the card
  over and 1 to 4 grade it.
-->
<script lang="ts">
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';
	import { romanizerOf } from '$lib/ui/romanizer.svelte';

	import Counts from '../Counts.svelte';
	import { gradeForKey } from '../review';
	import Answers from './Answers.svelte';
	import Done from './Done.svelte';
	import Flashcard from './Flashcard.svelte';
	import { Sitting } from './sitting.svelte';

	const sitting = new Sitting();
	const romanizer = romanizerOf(() => sitting.lang);

	function onkeydown(event: KeyboardEvent) {
		const target = event.target as HTMLElement | null;
		if (!sitting.current || target?.closest('input, textarea, select, [contenteditable]')) return;
		const grade = gradeForKey(event.key);
		if (event.key === ' ' && !sitting.revealed) {
			event.preventDefault();
			sitting.reveal();
		} else if (grade !== undefined && sitting.revealed) {
			event.preventDefault();
			void sitting.grade(grade);
		}
	}

	// A click into the clip's player, a cross-origin iframe, takes the keyboard
	// with it. Hand it back, or Space and 1 to 4 stop answering.
	function onblur() {
		setTimeout(() => {
			const active = document.activeElement;
			if (active instanceof HTMLIFrameElement) active.blur();
		});
	}
</script>

<svelte:window {onkeydown} {onblur} />

<svelte:head>
	<title>Sapling · Review words</title>
</svelte:head>

<main class="shell shell-wide shell-page">
	<PageHeader title="Words" eyebrow="Review" back={{ href: '/review', label: 'Back to the decks' }}>
		{#if sitting.queue}<Counts deck={sitting.queue} />{/if}
		<!-- Up here, out of the thumb's way. -->
		{#if sitting.canUndo}
			<button
				type="button"
				class="btn btn-ghost btn-small"
				disabled={sitting.saving.busy}
				onclick={sitting.undo}
			>
				Undo
			</button>
		{/if}
	</PageHeader>

	<Loaded from={sitting.opened}>
		{#snippet children({ queue, lang, now })}
			{#if sitting.current}
				<Flashcard
					card={sitting.current}
					revealed={sitting.revealed}
					clip={sitting.clip}
					{lang}
					romanizer={romanizer.current}
				/>
			{:else}
				<Done {queue} {now} />
			{/if}
			<Answers {sitting} {now} />
		{/snippet}
	</Loaded>
</main>

<style>
	/* The viewport less the app nav, so the buttons sit at the thumb on both
	   sides of the card. */
	.shell-page {
		min-height: calc(100dvh - 4.6rem - env(safe-area-inset-bottom));
		padding-block: 1.5rem 0;
	}

	@media (min-width: 48rem) {
		.shell-page {
			min-height: calc(100dvh - 3.55rem);
		}
	}

	/* A desk has height to spare: the card and its buttons sit together. */
	@media (min-width: 72rem) {
		.shell-page {
			justify-content: center;
			padding-block-end: 4rem;
		}
	}
</style>
