<!--
  The reader: one stored text with every word one tap from its meaning, a page at
  a time or following its recording. It grades nothing; a tap is a lookup.
-->
<script lang="ts">
	import { untrack } from 'svelte';

	import { recordLookup, recordStudy } from '$lib/db';
	import type { ReadingText } from '$lib/types';

	import LookupCard from '../LookupCard.svelte';
	import LookupPopover from '../LookupPopover.svelte';
	import { isTyping, wide } from '../screen';
	import { trackStudy } from '../track-study.svelte';
	import type { Vocabulary } from '../vocabulary.svelte';
	import { WordLookup } from '../word-lookup.svelte';
	import DeletePanel from './DeletePanel.svelte';
	import { Fullscreen } from './fullscreen.svelte';
	import PanelCard from './PanelCard.svelte';
	import Prose from './Prose.svelte';
	import { ReadAloud } from './read-aloud.svelte';
	import { Reader } from './reader.svelte';
	import ReaderBody from './ReaderBody.svelte';
	import ReaderHeader from './ReaderHeader.svelte';
	import RecordingPanel from './RecordingPanel.svelte';
	import Stage from './Stage.svelte';
	import Transcript from './Transcript.svelte';
	import { Translations } from './translations.svelte';

	interface Props {
		text: ReadingText;
		vocabulary: Vocabulary;
	}

	let { text, vocabulary }: Props = $props();

	// One text per mount: the page keys this component on its id.
	const reader = untrack(() => new Reader(text, vocabulary));
	const translations = untrack(() => new Translations(text));
	const { player } = reader;
	const aloud = new ReadAloud();
	const fullscreen = new Fullscreen();
	const lookup = untrack(
		() =>
			new WordLookup(vocabulary, reader, (word) => {
				panel = undefined;
				player.pause();
				void recordLookup(word.text, reader.text.id, word.itemId);
			})
	);
	trackStudy(
		(span) => recordStudy(reader.text.id, span.at, span.ms),
		() => !player.paused
	);

	/** What the panel holds. The word card is there on a phone only, as a sheet. */
	let panel = $state<'delete' | 'recording'>();
	const panelOpen = $derived(panel !== undefined || (lookup.open !== undefined && !wide.current));

	let spread = $state<HTMLDivElement | null>(null);
	let pictureWidth = $state(0);

	$effect(() => {
		if (!reader.following) fullscreen.exit();
	});

	$effect(() => {
		void reader.pageIndex;
		close();
		aloud.stop();
	});

	function close() {
		lookup.close();
		panel = undefined;
	}

	function show(kind: 'delete' | 'recording') {
		lookup.close();
		panel = kind;
	}

	function translate(segments: readonly number[]) {
		player.pause();
		translations.toggle(segments);
	}

	/** Letters press no button and move no caret, so they work whatever is focused. */
	const LETTERS: Record<string, () => void> = {
		a: () => player.seekTo(player.previousLine),
		s: () => player.replay(),
		d: () => player.seekTo(player.nextLine),
		q: () => (player.autoPause = !player.autoPause),
		f: () => fullscreen.toggle(spread)
	};
	const BARE: Record<string, () => void> = {
		' ': () => player.toggle(),
		ArrowLeft: () => player.replay(),
		ArrowRight: () => player.seekTo(player.nextLine)
	};

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			fullscreen.exit();
			close();
			return;
		}
		if (event.metaKey || event.ctrlKey || event.altKey || isTyping()) return;

		let run: (() => void) | undefined;
		if (lookup.open && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
			run = () => lookup.step(event.key === 'ArrowLeft' ? -1 : 1);
		} else if (reader.following && player.playable) {
			const pressable = document.activeElement?.matches('button, a, video, iframe');
			run = LETTERS[event.key.toLowerCase()] ?? (pressable ? undefined : BARE[event.key]);
		}
		if (!run) return;
		event.preventDefault();
		run();
	}
</script>

<svelte:window {onkeydown} />

<main class="shell shell-broad" class:shell-follow={reader.following}>
	<div
		class="spread reader"
		class:is-following={reader.following}
		class:is-fs={fullscreen.active}
		bind:this={spread}
	>
		{#if !fullscreen.active}
			<ReaderHeader
				{reader}
				{panel}
				lang={vocabulary.lang}
				{aloud}
				translated={translations.allShown(reader.shownSegments)}
				ontranslate={() => translate(reader.shownSegments)}
				onpanel={show}
			/>
		{/if}

		<div
			class="text-col"
			class:has-tail={!reader.following || panelOpen}
			style:--picture-width="{pictureWidth}px"
		>
			{#if reader.following}
				{#snippet caption()}<Prose {reader} {lookup} {translations} />{/snippet}
				<Stage
					{player}
					fullscreen={fullscreen.active}
					onexit={() => fullscreen.exit()}
					caption={player.line >= 0 ? caption : undefined}
					bind:width={pictureWidth}
				/>
			{/if}
			{#if !fullscreen.active}
				<div class="body">
					<ReaderBody
						{reader}
						{lookup}
						{translations}
						canFullscreen={fullscreen.available}
						onfullscreen={() => fullscreen.toggle(spread)}
						ontranslate={() => translate([player.line])}
					/>
				</div>
			{/if}
		</div>

		<!-- One slot: a facing page from 48rem, a sheet at the foot of a phone. -->
		<aside class="card-col" class:is-open={panelOpen}>
			{#if panel === 'recording'}
				<RecordingPanel {reader} onclose={close} />
			{:else if panel === 'delete'}
				<DeletePanel textId={reader.text.id} onclose={close} />
			{:else if panelOpen}
				<PanelCard><LookupCard {lookup} {vocabulary} /></PanelCard>
			{:else if reader.following && wide.current && !fullscreen.active}
				<Transcript {reader} />
			{/if}
		</aside>

		{#if wide.current}
			<LookupPopover {lookup} {vocabulary} root={() => spread} />
		{/if}
	</div>
</main>

<style>
	.shell {
		padding-block: 1.5rem 4rem;
		/* The garden's bed colours, softened: this is a text, not a progress bar. */
		--u-new: color-mix(in srgb, var(--accent) 55%, transparent);
		--u-young: color-mix(
			in srgb,
			color-mix(in srgb, var(--primary) 55%, var(--amber)) 55%,
			transparent
		);
		--u-solid: color-mix(in srgb, var(--primary) 55%, transparent);
	}

	.text-col {
		max-width: var(--measure);
	}

	/*
	 * Scroll room for the sheet over the foot of a phone. Always there when paged, so a tap does
	 * not make the page scrollable.
	 */
	.text-col.has-tail {
		padding-bottom: 45dvh;
	}

	.card-col.is-open {
		position: fixed;
		z-index: 20;
		left: 0;
		right: 0;
		bottom: 0;
		max-height: 45dvh;
		overflow-y: auto;
		padding-inline: var(--gutter);
		padding-bottom: env(safe-area-inset-bottom);
	}

	@media (min-width: 48rem) {
		.text-col.has-tail {
			padding-bottom: 0;
		}

		.card-col.is-open {
			position: sticky;
			z-index: auto;
			top: 1rem;
			max-height: none;
			overflow: visible;
			padding: 0;
		}

		/* Following, the spread fits the viewport and the transcript scrolls inside itself. */
		.shell-follow {
			padding-block: 1.5rem;
		}

		.reader.is-following {
			height: calc(100dvh - 3rem);
			grid-template-rows: auto minmax(0, 1fr);
			align-items: stretch;
		}

		.is-following .text-col,
		.is-following .card-col {
			display: flex;
			flex-direction: column;
			min-height: 0;
			max-width: none;
			overflow-y: auto;
		}

		.is-following .card-col.is-open {
			position: static;
		}

		/* A caption belongs to its picture, so the rows under it take its measured
		   width, never less than the reading measure. */
		.is-following .body {
			flex: 0 0 auto;
			width: min(100%, max(var(--picture-width), var(--measure)));
			margin-inline: auto;
		}
	}

	@media (min-width: 72rem) {
		.reader {
			grid-template-columns: 3fr 2fr;
		}

		/* A recording is the one thing that is better large: no cap on the page. */
		.shell-follow {
			max-width: none;
		}

		.reader.is-following {
			grid-template-columns: minmax(0, 1fr) minmax(20rem, 28rem);
		}
	}

	/* Fullscreen, the stage covers the screen and an open sheet floats over it. */
	.reader.is-fs .card-col.is-open {
		position: fixed;
		z-index: 20;
		top: 3.5rem;
		right: 1rem;
		bottom: auto;
		left: auto;
		width: min(24rem, 40vw);
		max-height: calc(100vh - 8rem);
		overflow-y: auto;
		padding: 0;
	}
</style>
