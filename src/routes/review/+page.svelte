<!--
  The Review tab (`docs/cards.md`): Anki-style flashcards, and with the
  writing screen the only place a card is graded. Two decks — Words (`read`,
  `recall`, `listen`) and Writing (`write`, which is the `/write` screen) —
  each with its due and new counts. The core decides the queue (`reviewQueue`:
  learning steps, then reviews, then new cards to the daily limit, siblings
  buried, reviews held to the day's cap); this page shows its head, front
  first. While a cap holds owed cards back the counts read "N today · M owed"
  (`countsOf`); the deck's limits and order are `/review/options`.

  Show answer (Space) turns the card over; Again/Hard/Good/Easy (1–4) grade it,
  each button carrying the interval the core computed. A grade is one
  `reviewCard`; Undo reverts this session's last one and puts its card back on
  the front. A `listen` card whose audio cannot play here is skipped for the
  session, not graded. `?deck=words` is the study view; without it, the decks.

  A word card can hold the word heard in one of the learner's imported videos
  (`clipsFor`): on a `read` front, the cue's line with the word marked; on a
  back, "Heard in" with the line's reading and its recording, played only on a
  press, so the back's own audio is unchanged. One clip per term for the
  session (`clipPicker`), looked up ahead for the next cards, so the front's
  sentence is the back's and an undo shows it again.
-->
<script lang="ts">
	import { browser } from '$app/environment';
	import { page } from '$app/state';

	import HeardClip from '$lib/challenges/blocks/HeardClip.svelte';
	import {
		clipsFor,
		getProfile,
		reviewCard,
		reviewDecks,
		reviewQueue,
		undoCardReview
	} from '$lib/db';
	import { syncRemotes } from '$lib/remotes';
	import { tokenizeByTerms } from '$lib/reading/tokenize';
	import { itemReadingTokens, loadRomanizer, type Romanizer } from '$lib/romanize';
	import { primarySubtag, targetTagOf } from '$lib/text';
	import { speak, ttsAvailable } from '$lib/tts';
	import type { Clip, DeckSummary, Face, QueuedCard, ReviewQueue } from '$lib/types';
	import BackLink from '$lib/ui/BackLink.svelte';
	import RubyText from '$lib/ui/RubyText.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';
	import Spinner from '$lib/ui/Spinner.svelte';

	import {
		clipPicker,
		countsOf,
		durationOf,
		formatInterval,
		GRADES,
		gradeForKey,
		markTerm,
		nextCard
	} from './review';

	const studying = $derived(page.url.searchParams.get('deck') === 'words');

	let loading = $state(true);
	let loadError = $state('');
	let lang = $state<string | undefined>(undefined);
	let chinese = $state(false);
	let romanizer = $state.raw<Romanizer | null>(null);
	let decks = $state<DeckSummary[]>([]);
	let queue = $state<ReviewQueue | null>(null);
	let now = $state(Date.now());

	/** Cards this session passed over: a `listen` card with no audio here. */
	let skipped = $state<Set<string>>(new Set());
	/** A card an undo put back, shown before the queue's head. */
	let restored = $state<QueuedCard | undefined>(undefined);
	/** This session's reviews, newest last: what Undo reverts. */
	let filed = $state<{ reviewId: string; card: QueuedCard }[]>([]);
	let revealed = $state(false);
	let busy = $state(false);
	let saveError = $state('');
	let shownAt = Date.now();
	let filedAny = false;
	/** The current card's `context` face; a failed player hides the recording. */
	let clip = $state<Clip | undefined>(undefined);
	let clipFailed = $state(false);
	/** Each term's one clip this session, front and back alike. */
	const clipOf = clipPicker((term) => clipsFor([term]));
	/** Drops a lookup answered after its card has left the front. */
	let clipGeneration = 0;

	const current = $derived(queue ? nextCard(queue.cards, skipped, restored) : undefined);
	const words = $derived(decks.find((d) => d.deck === 'words'));
	const writing = $derived(decks.find((d) => d.deck === 'writing'));

	async function load() {
		const [profile, loadedDecks, loadedQueue] = await Promise.all([
			getProfile(),
			reviewDecks(),
			reviewQueue()
		]);
		lang = targetTagOf(profile);
		chinese = primarySubtag(lang) === 'zh';
		decks = loadedDecks;
		queue = loadedQueue;
		now = Date.now();
	}

	$effect(() => {
		if (!browser) return;
		let cancelled = false;
		load()
			.then(() => {
				if (cancelled) return;
				loading = false;
				loadRomanizer(lang)
					.then((loaded) => {
						if (!cancelled) romanizer = loaded;
					})
					.catch(() => {});
			})
			.catch((cause) => {
				if (cancelled) return;
				loadError = cause instanceof Error ? cause.message : 'Could not open Review.';
				loading = false;
			});
		return () => {
			cancelled = true;
		};
	});

	$effect(() => () => {
		if (filedAny) void syncRemotes();
	});

	// A new card on the front: its clock starts, and a `listen` card speaks —
	// or, with no audio here, is skipped for the session.
	$effect(() => {
		const card = current;
		if (!card || !studying) return;
		revealed = false;
		shownAt = Date.now();
		findClip(card);
		if (card.front.includes('audio')) {
			if (ttsAvailable(lang)) void speak(card.item.term, lang);
			else skipped = new Set([...skipped, card.card]);
		}
	});

	// A learning step due later today: wait for it, then read the queue again.
	$effect(() => {
		const later = queue?.later;
		if (!studying || current || later === undefined) return;
		const timer = setTimeout(() => void load(), Math.max(1000, later - Date.now()));
		return () => clearTimeout(timer);
	});

	function hasContext(card: QueuedCard): boolean {
		return card.front.includes('context') || card.back.includes('context');
	}

	/** A failure is no clip. */
	function findClip(card: QueuedCard): void {
		const generation = ++clipGeneration;
		clip = undefined;
		clipFailed = false;
		if (!hasContext(card)) return;
		void clipOf(card.item.term).then((found) => {
			if (generation === clipGeneration) clip = found;
		});
	}

	// The next cards' clips, asked ahead, so a sentence on a front is there
	// when the card is rather than a moment after.
	$effect(() => {
		if (!studying || !queue) return;
		for (const card of queue.cards.slice(0, 3)) {
			if (hasContext(card)) void clipOf(card.item.term);
		}
	});

	function reveal() {
		if (!current || revealed) return;
		revealed = true;
		if (current.back.includes('audio') && ttsAvailable(lang)) void speak(current.item.term, lang);
	}

	async function grade(value: number) {
		const card = current;
		if (!card || !revealed || busy) return;
		busy = true;
		saveError = '';
		try {
			const { reviewId } = await reviewCard(card.card, value, durationOf(shownAt, Date.now()));
			filed = [...filed, { reviewId, card }];
			filedAny = true;
			restored = undefined;
			await load();
		} catch (cause) {
			saveError = cause instanceof Error ? cause.message : 'Could not save that review.';
		} finally {
			busy = false;
		}
	}

	async function undo() {
		const last = filed.at(-1);
		if (!last || busy) return;
		busy = true;
		saveError = '';
		try {
			await undoCardReview(last.reviewId);
			filed = filed.slice(0, -1);
			await load();
			restored = last.card;
			revealed = false;
			shownAt = Date.now();
		} catch (cause) {
			saveError = cause instanceof Error ? cause.message : 'Could not undo that review.';
		} finally {
			busy = false;
		}
	}

	function onkeydown(event: KeyboardEvent) {
		if (!studying || !current) return;
		const target = event.target as HTMLElement | null;
		if (target?.closest('input, textarea, select, [contenteditable]')) return;
		if (event.key === ' ' && !revealed) {
			event.preventDefault();
			reveal();
			return;
		}
		const value = gradeForKey(event.key);
		if (value !== undefined && revealed) {
			event.preventDefault();
			void grade(value);
		}
	}

	// A click into the clip's player (a cross-origin iframe) takes the keyboard
	// with it; hand it back so Space and 1–4 still answer. Clicks keep working.
	function onblur() {
		setTimeout(() => {
			const active = document.activeElement;
			if (active instanceof HTMLIFrameElement) active.blur();
		});
	}

	/** The word's reading, the local romanizer's inside the word where there is one. */
	function readingOf(card: QueuedCard): string {
		const tokens = itemReadingTokens(card.item, romanizer);
		if (!tokens) return '';
		return tokens
			.map((token) => token.reading ?? '')
			.filter((reading) => reading !== '')
			.join(' ');
	}

	function shows(card: QueuedCard, face: Face, back: boolean): boolean {
		return card.front.includes(face) || (back && card.back.includes(face));
	}
</script>

<svelte:window {onkeydown} {onblur} />

<svelte:head>
	<title>Sapling · Review</title>
</svelte:head>

<main class="shell shell-wide" class:study={studying}>
	{#if studying}
		<header class="topbar ll-rise">
			<BackLink href="/review" label="Back to the decks" />
			<div class="identity">
				<p class="eyebrow">Review</p>
				<h1>Words</h1>
			</div>
			{#if queue}
				<p class="counts" aria-live="polite">
					{#each countsOf(queue) as count, i (count.kind)}{#if i > 0}
							·
						{/if}<span class={count.kind}>{count.value}</span>
						{count.label}{/each}
				</p>
			{/if}
			<!-- Up here, out of the thumb's way: the foot holds only the card's buttons. -->
			{#if filed.length > 0}
				<button
					type="button"
					class="btn btn-ghost undo"
					disabled={busy}
					onclick={() => void undo()}
				>
					Undo
				</button>
			{/if}
		</header>

		{#if loadError}
			<section class="card"><p class="error" role="alert">{loadError}</p></section>
		{:else if loading}
			<div class="loading"><Spinner /></div>
		{:else if current}
			{@const back = revealed}
			<section class="card flashcard ll-rise" aria-live="polite">
				{#if shows(current, 'term', back)}
					{@const tokens = itemReadingTokens(current.item, romanizer)}
					<p class="term" {lang}>
						{#if back && shows(current, 'reading', true) && tokens}
							<RubyText {tokens} />
						{:else}
							{current.item.term}
						{/if}
					</p>
				{:else if shows(current, 'reading', back) && readingOf(current)}
					<p class="reading">{readingOf(current)}</p>
				{/if}
				{#if shows(current, 'meaning', back)}
					<p class="meaning">{current.item.meaning}</p>
				{/if}
				{#if shows(current, 'audio', back)}
					<SpeakButton text={current.item.term} {lang} label="Hear it" />
				{/if}
				{#if back && shows(current, 'notes', true) && current.item.notes}
					<p class="notes">{current.item.notes}</p>
				{/if}
				{#if clip && shows(current, 'context', back) && (!back || clipFailed)}
					{@const tokens = romanizer
						? romanizer.tokenize(clip.text, [current.item.term])
						: tokenizeByTerms(clip.text, [current.item.term])}
					<!-- The line alone: its reading and recording are the back's. -->
					<p class="cue" {lang}>
						{#each markTerm(tokens, current.item.term) as token, index (index)}{#if token.marked}<mark
									>{token.text}</mark
								>{:else}{token.text}{/if}{/each}
					</p>
				{:else if back && clip && shows(current, 'context', true)}
					<div class="context">
						<HeardClip
							{clip}
							showText
							tokens={shows(current, 'reading', true)
								? romanizer?.tokenize(clip.text, [current.item.term])
								: null}
							{lang}
							onfail={() => (clipFailed = true)}
						/>
					</div>
				{/if}
			</section>

			<!-- One slot at the foot for both sides of the card, so the thumb that
			     turned it over is already on the grades. -->
			<div class="actions">
				{#if saveError}
					<p class="error" role="alert">{saveError}</p>
				{/if}
				{#if !revealed}
					<button type="button" class="btn btn-primary btn-block show" onclick={reveal}>
						Show answer <span class="key">Space</span>
					</button>
				{:else}
					<div class="grades" role="group" aria-label="How well did you know it?">
						{#each GRADES as option, i (option.grade)}
							<button
								type="button"
								class="btn grade"
								class:btn-primary={option.grade === 3}
								disabled={busy}
								onclick={() => void grade(option.grade)}
							>
								<span class="grade-label">{option.label}</span>
								<span class="grade-when">{formatInterval(current.intervals[i] ?? now, now)}</span>
							</button>
						{/each}
					</div>
				{/if}
			</div>
		{:else}
			<section class="card done ll-rise">
				{#if queue?.later !== undefined}
					<h2>A card comes back in {formatInterval(queue.later, now)}</h2>
					<p>A learning step is still to come today. This page brings it when it is time.</p>
				{:else}
					<h2>Done for today</h2>
					{#if queue && queue.owed > queue.due}
						<p>
							{queue.owed - queue.due} more are owed. Your daily review limit keeps them for tomorrow
							(<a href="/review/options">options</a>).
						</p>
					{/if}
					<p>Practice uses the words you have learnt here.</p>
					<a class="btn btn-primary" href="/learn">Practise</a>
				{/if}
			</section>
		{/if}

		{#if saveError && !current}
			<p class="error" role="alert">{saveError}</p>
		{/if}
	{:else}
		<header class="page-head ll-rise">
			<p class="eyebrow">Remember what you have</p>
			<h1>Review</h1>
			<p>Flashcards for the words in your garden. What you learn here, practice puts to use.</p>
		</header>

		{#if loadError}
			<section class="card"><p class="error" role="alert">{loadError}</p></section>
		{:else if loading}
			<div class="loading"><Spinner /></div>
		{:else}
			<div class="decks">
				<!-- The heading's link covers the card; Options sits above it. -->
				<div class="card deck ll-rise">
					<h2><a class="deck-open" href="/review?deck=words">Words</a></h2>
					<p class="deck-copy">Read, recall and hear your words.</p>
					<div class="deck-foot">
						<p class="deck-counts">
							{#each countsOf(words ?? { due: 0, owed: 0, new: 0 }) as count, i (count.kind)}{#if i > 0}
									·
								{/if}<span class={count.kind}>{count.value}</span>
								{count.label}{/each}
						</p>
						<a class="btn btn-ghost deck-options" href="/review/options">Options</a>
					</div>
				</div>
				{#if chinese}
					<a class="card deck ll-rise" href="/write" style="animation-delay: 60ms">
						<h2>Writing</h2>
						<p class="deck-copy">Write the characters of words you know, stroke by stroke.</p>
						<p class="deck-counts">
							<span class="due">{writing?.due ?? 0}</span> due ·
							<span class="new">{writing?.new ?? 0}</span> new
						</p>
					</a>
				{/if}
			</div>
		{/if}
	{/if}
</main>

<style>
	/* Width and the side gutter are the global `.shell`'s; only the vertical
	   rhythm is this route's. */
	.shell {
		display: flex;
		flex-direction: column;
		gap: var(--gap);
		padding-block: 1.5rem 4rem;
	}

	/* Cards span the shell like the header above them; the prose inside keeps
	   its own `--measure`. */
	.card {
		max-width: none;
	}

	.loading {
		display: grid;
		place-items: center;
		min-height: 50dvh;
	}

	.topbar {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}

	.identity {
		min-width: 0;
		flex: 1;
	}

	.eyebrow {
		margin: 0;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.14em;
		text-transform: uppercase;
	}

	.topbar h1,
	.page-head h1 {
		margin: 0;
		font-size: 1.55rem;
		line-height: 1.1;
	}

	.page-head p {
		margin: 0.3rem 0 0;
		max-width: var(--measure);
	}

	.counts,
	.deck-counts {
		margin: 0;
		font-size: 0.9rem;
		font-weight: 700;
		white-space: nowrap;
	}

	.due {
		color: var(--primary-strong);
	}

	.owed {
		color: var(--danger);
	}

	.new {
		color: var(--accent);
	}

	.flashcard {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.6rem;
		min-height: 14rem;
		justify-content: center;
		text-align: center;
	}

	.term {
		margin: 0;
		font-size: 2.4rem;
		line-height: 1.3;
	}

	.reading {
		margin: 0;
		color: var(--accent);
		font-size: 1.2rem;
		font-weight: 600;
	}

	.meaning {
		margin: 0;
		font-size: 1.15rem;
		max-width: var(--measure);
	}

	.notes {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.9rem;
		max-width: var(--measure);
	}

	.cue {
		margin: 0;
		max-width: var(--measure);
		font-size: 1.15rem;
		line-height: 1.5;
	}

	.cue mark {
		padding: 0 0.1em;
		border-radius: 0.2em;
		background: color-mix(in srgb, var(--accent) 22%, transparent);
		color: inherit;
		font-weight: 700;
	}

	/* A bounded column of its own: the stage's width is a share of it. */
	.context {
		width: min(100%, 18rem);
		margin-top: 0.4rem;
		padding-top: 0.8rem;
		border-top: 1px solid var(--border);
		text-align: left;
	}

	/*
	  The study view fills the viewport less the app nav (the numbers `/learn`
	  uses): the card takes the room and the buttons sit at the foot, just
	  above the phone's tab bar, on both sides of the card. Sticky, so a tall
	  back (a clip, long notes) scrolls under them rather than pushing them off;
	  no fill of its own, which would show against the fixed paper behind it —
	  the buttons are opaque and so is the card that passes beneath.
	*/
	.shell.study {
		min-height: calc(100dvh - 4.6rem - env(safe-area-inset-bottom));
		padding-block-end: 0;
	}

	.study .flashcard {
		flex: 1;
	}

	.actions {
		--action-height: 3.75rem;
		position: sticky;
		bottom: calc(4.6rem + env(safe-area-inset-bottom));
		z-index: 1;
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		margin-top: auto;
		padding-block: 0.5rem 0.75rem;
	}

	.actions .error {
		margin: 0;
		text-align: center;
	}

	/* The same height as the grade row, so turning the card over moves nothing. */
	.show {
		min-height: var(--action-height);
	}

	.key {
		margin-left: 0.4rem;
		font-size: 0.75rem;
		opacity: 0.7;
	}

	.grades {
		display: grid;
		grid-template-columns: 1fr 0.8fr 1fr 0.8fr;
		gap: 0.5rem;
	}

	.grade {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.15rem;
		min-height: var(--action-height);
		padding: 0.5rem 0.25rem;
	}

	.grade-label {
		font-weight: 700;
	}

	.grade-when {
		font-size: 0.75rem;
		opacity: 0.8;
	}

	@media (min-width: 48rem) {
		.shell.study {
			min-height: calc(100dvh - 3.55rem);
		}

		.actions {
			bottom: 0;
			padding-block-end: 1.5rem;
		}
	}

	/* A desk has height to spare: the card and its buttons sit together in
	   the middle rather than a window's height apart. */
	@media (min-width: 72rem) {
		.shell.study {
			justify-content: center;
			padding-block-end: 4rem;
		}

		.study .flashcard {
			flex: none;
		}

		.actions {
			position: static;
			margin-top: 0;
			padding-block: 0;
		}
	}

	.done,
	.deck {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.5rem;
	}

	.done h2,
	.done p,
	.deck h2,
	.deck-copy {
		margin: 0;
	}

	.decks {
		display: grid;
		gap: var(--gap);
	}

	@media (min-width: 48rem) {
		.decks {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	.deck {
		position: relative;
		color: inherit;
		text-decoration: none;
	}

	.deck-open {
		color: inherit;
		text-decoration: none;
	}

	/* The whole card opens the deck, as it did when it was one link. */
	.deck-open::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: inherit;
	}

	.deck-foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
		align-self: stretch;
	}

	.deck-options {
		position: relative;
		z-index: 1;
	}

	.error {
		color: var(--danger);
	}
</style>
