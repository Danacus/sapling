<!-- One open book: pdf.js's own scroll, a rail of pages, and the words on this one. -->
<script lang="ts">
	import { page as route } from '$app/state';
	import { untrack, type Snippet } from 'svelte';

	import { recordTextbookStudy } from '$lib/db';
	import type { ViewerDocument } from '$lib/ocr/pdf';
	import type { WordPosition } from '$lib/reading';
	import IconButton from '$lib/ui/IconButton.svelte';
	import { revealDelta } from '$lib/ui/word-nav';

	import LookupCard from '../LookupCard.svelte';
	import LookupPopover from '../LookupPopover.svelte';
	import { broad, isTyping, wide } from '../screen';
	import { trackStudy } from '../track-study.svelte';
	import type { Vocabulary } from '../vocabulary.svelte';
	import { WordLookup } from '../word-lookup.svelte';
	import Words from '../Words.svelte';
	import BookToolbar from './BookToolbar.svelte';
	import BottomBar from './BottomBar.svelte';
	import OnThisPage from './OnThisPage.svelte';
	import { overlayPages, type OverlayData } from './overlays.svelte';
	import { boxOf, fileTitle, isUnsure, placeWords } from './printed-page';
	import PageLines from './PageLines.svelte';
	import PageRail from './PageRail.svelte';
	import { PageReader } from './page-reader.svelte';
	import { PageWords } from './page-words.svelte';
	import { PdfView } from './pdf-view.svelte';
	import ReadingProgress from './ReadingProgress.svelte';
	import Sheet from './Sheet.svelte';

	interface Props {
		doc: ViewerDocument;
		file: File;
		vocabulary: Vocabulary;
		error: string;
		openFile: Snippet;
	}

	let { doc, file, vocabulary, error, openFile }: Props = $props();

	// One book per mount: the page keys this component on it.
	const view = untrack(
		() =>
			new PdfView(doc, file, {
				onleave: () => {
					lookup.close();
					listing = false;
				},
				// The popover's word goes with the redrawn page.
				onrescale: () => {
					if (wide.current) lookup.close();
				}
			})
	);
	const reader = untrack(() => new PageReader(doc, () => view.page, vocabulary.lang));
	const words = untrack(() => new PageWords(reader, () => view.page, vocabulary));
	const lookup = untrack(() => new WordLookup(vocabulary, words));
	trackStudy((span) => recordTextbookStudy(span.at, span.ms));

	const lang = $derived(vocabulary.lang);
	const failure = $derived(reader.errors.get(view.page));
	const reading = $derived(reader.reading === view.page);
	const missing = $derived(words.text ? words.missing.length : undefined);

	/** The rail follows the width until the learner says otherwise. */
	let rail = $derived(broad.current);
	let panel = $state(true);
	const showRail = $derived(wide.current && rail);
	const showPanel = $derived(wide.current && panel);
	let asLines = $state(false);
	let listing = $state(false);

	const debug = $derived(route.url.searchParams.has('debug'));
	const overlays = $derived.by(() => {
		const drawn = new Map<number, OverlayData>();
		for (const page of [view.page, view.page + 1]) {
			const text = reader.texts.get(page);
			if (!text) continue;
			const { lines, size } = text;
			drawn.set(page, {
				marks: placeWords(lines, page === view.page ? words.words : words.annotate(lines), size),
				unsure: lines.filter(isUnsure).map((line) => boxOf(line, size)),
				debug: debug ? lines.map((line) => boxOf(line, size)) : []
			});
		}
		return drawn;
	});
	overlayPages(
		view,
		() => overlays,
		() => lookup.open,
		(page, at) => {
			view.settleOn(page);
			lookup.pick(at);
		}
	);

	const pageElement = (): HTMLElement | undefined => view.viewer?.getPageView(view.page - 1)?.div;

	function reveal(at: WordPosition) {
		const container = view.viewer?.container;
		const el = pageElement()?.querySelector(`[data-word="${at.line}:${at.offset}"]`);
		if (wide.current && container && el) {
			const { x, y } = revealDelta(
				container.getBoundingClientRect(),
				el.getBoundingClientRect(),
				48
			);
			container.scrollBy({ left: x, top: y, behavior: 'smooth' });
		}
		lookup.pick(at);
	}

	const KEYS: Record<string, () => void> = {
		ArrowLeft: () => (lookup.open ? lookup.step(-1) : view.goTo(view.page - 1)),
		ArrowRight: () => (lookup.open ? lookup.step(1) : view.goTo(view.page + 1)),
		PageUp: () => view.goTo(view.page - 1),
		PageDown: () => view.goTo(view.page + 1),
		Home: () => view.goTo(1),
		End: () => view.goTo(doc.count),
		'+': () => view.stepZoom(1),
		'=': () => view.stepZoom(1),
		'-': () => view.stepZoom(-1),
		'0': () => view.setZoom('page-fit'),
		'[': () => (rail = !rail),
		']': () => (panel = !panel)
	};

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			if (lookup.open) lookup.close();
			else listing = false;
			return;
		}
		const run = KEYS[event.key];
		if (!run || event.ctrlKey || event.metaKey || event.altKey || isTyping()) return;
		event.preventDefault();
		run();
	}
</script>

<svelte:window {onkeydown} />

{#snippet onThisPage()}
	<OnThisPage {words} {lang} failed={failure !== undefined} onreveal={reveal} />
{/snippet}

<!-- On a phone the printed line is small, so the card leads with it, larger. -->
{#snippet larger()}
	{#if lookup.open}
		<p class="larger" {lang}>
			<Words
				words={words.shown[lookup.open.line] ?? []}
				line={lookup.open.line}
				open={lookup.open}
				onpick={(at) => lookup.pick(at)}
			/>
		</p>
	{/if}
{/snippet}

<main class="shell shell-full">
	<BookToolbar {view} title={fileTitle(file)} {missing} bind:rail bind:panel {openFile} />
	{#if error || view.error || failure}
		<p class="error" role="alert">{error || view.error || failure}</p>
	{/if}

	<div class="viewer" class:has-rail={showRail} class:has-panel={showPanel}>
		{#if showRail}<PageRail {view} />{/if}
		<div class="desk">
			<div class="viewport" class:dragging={view.dragging} {@attach view.attach}>
				<div class="pdfViewer"></div>
			</div>
			{#if asLines && !wide.current}
				<PageLines {words} {lookup} {lang} failed={failure !== undefined} />
			{/if}
		</div>
		{#if showPanel}
			<aside class="panel" aria-label="Words on this page">
				{#if reading}<ReadingProgress {reader} />{:else}{@render onThisPage()}{/if}
			</aside>
		{/if}
	</div>

	{#if wide.current}
		<LookupPopover {lookup} {vocabulary} root={pageElement} />
	{:else}
		{#if lookup.open}
			<Sheet label={`The word ${lookup.open.word.text}`}>
				<LookupCard {lookup} {vocabulary} context={larger} />
			</Sheet>
		{:else if listing}
			<Sheet label="On this page">
				<div class="sheet-close">
					<IconButton icon="close" label="Close" onclick={() => (listing = false)} />
				</div>
				{@render onThisPage()}
			</Sheet>
		{:else if reading}
			<div class="reading"><ReadingProgress {reader} /></div>
		{/if}
		<BottomBar
			{view}
			bind:asLines
			{missing}
			{listing}
			onwords={() => {
				lookup.close();
				listing = !listing;
			}}
		/>
	{/if}
</main>

<style>
	/* The desk is a shade under the chrome, so the page is the brightest thing here. */
	.shell {
		--u-solid: var(--primary);
		--u-young: color-mix(in srgb, var(--primary) 55%, var(--amber));
		--u-new: var(--accent);
		--desk: color-mix(in srgb, var(--surface-alt) 82%, var(--text-muted));
		display: flex;
		flex-direction: column;
		height: 100dvh;
		padding-block: 0.5rem 0;
	}

	:global(:root[data-theme='dark']) .shell {
		--desk: color-mix(in srgb, var(--bg) 70%, black);
	}

	.error {
		flex: none;
		margin: 0 0 0.5rem;
	}

	.viewer {
		display: grid;
		flex: 1 1 auto;
		min-height: 0;
		grid-template: minmax(0, 1fr) / minmax(0, 1fr);
		gap: var(--gap);
	}

	/* Full-bleed on a phone. */
	.desk {
		position: relative;
		margin-inline: calc(-1 * var(--gutter));
		overflow: hidden;
		background: var(--desk);
	}

	/* pdf.js requires its container to be absolutely positioned. The pinch is
	   ours, so the browser is left one-finger scrolling only. */
	.viewport {
		position: absolute;
		inset: 0;
		z-index: 0;
		overflow: auto;
		overscroll-behavior: contain;
		scrollbar-width: thin;
		touch-action: pan-x pan-y;
		user-select: none;
		cursor: grab;
		--page-margin: 1px auto 6px;
	}

	.viewport.dragging {
		cursor: grabbing;
	}

	.pdfViewer {
		padding-block: 0.5rem;
	}

	/* On a pseudo-element, because pdf.js's page has a 9px transparent border its
	   fit maths counts on, and a shadow on the page would float that far off. */
	.viewport :global(.page)::before {
		content: '';
		position: absolute;
		inset: 0;
		z-index: -1;
		box-shadow:
			0 10px 30px rgb(0 0 0 / 18%),
			0 1px 3px rgb(0 0 0 / 16%);
		pointer-events: none;
	}

	.larger {
		margin: 0 0 1rem;
		padding: 0.5rem 0.9rem;
		border-radius: var(--radius);
		background: var(--surface-alt);
		font-size: 1.5rem;
		line-height: 2.1;
		overflow-wrap: anywhere;
	}

	.sheet-close {
		display: flex;
		justify-content: flex-end;
		margin-bottom: -1.9rem;
	}

	.reading {
		position: fixed;
		z-index: 15;
		left: var(--gutter);
		right: var(--gutter);
		bottom: calc(4.5rem + env(safe-area-inset-bottom));
		padding: 1.1rem 1.15rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow);
	}

	@media (min-width: 48rem) {
		.shell {
			padding-block: 0.5rem var(--gutter);
		}

		.viewer.has-panel {
			grid-template-columns: minmax(0, 1fr) minmax(16rem, 22rem);
		}

		.viewer.has-rail {
			grid-template-columns: 6.5rem minmax(0, 1fr);
		}

		.viewer.has-rail.has-panel {
			grid-template-columns: 6.5rem minmax(0, 1fr) minmax(16rem, 22rem);
		}

		.desk {
			margin-inline: 0;
			border: 1px solid var(--border);
			border-radius: var(--radius-lg);
		}

		.panel {
			align-self: start;
			max-height: 100%;
			overflow-y: auto;
			overscroll-behavior: contain;
			scrollbar-width: thin;
			padding: 1.25rem;
			border: 1px solid var(--border);
			border-radius: var(--radius-lg);
			background: var(--surface);
		}
	}

	@media (min-width: 72rem) {
		.shell {
			max-width: none;
		}
	}
</style>
