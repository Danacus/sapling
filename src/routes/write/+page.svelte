<!--
  The Writing deck, Chinese only: the `write` cards the core hands out
  (`writingSession` — owed ones first, then a few new ones from words whose
  `read` card is a week stable), one at a time, each blanked inside a word the
  learner knows, with its reading from the local romanizer and the word's
  meaning. The core decides the level and grades the outcome from its facts;
  this page draws it and files each one as a card review as it finishes. The
  remotes run when the session ends and when the page is left, so the practice
  reaches sync and Taal (as `writing` study time) as leaving a text does.
-->
<script lang="ts">
	import { browser } from '$app/environment';

	import { getProfile, recordWriting, writingSession } from '$lib/db';
	import { syncRemotes } from '$lib/remotes';
	import { loadRomanizer, type Romanizer } from '$lib/romanize';
	import { primarySubtag, targetTagOf } from '$lib/text';
	import type { WritingCard } from '$lib/types';
	import BackLink from '$lib/ui/BackLink.svelte';
	import Spinner from '$lib/ui/Spinner.svelte';
	import CharacterWriter from '$lib/writing/CharacterWriter.svelte';
	import { blankedWord, readingInWord } from '$lib/writing/prompt';

	let loading = $state(true);
	let loadError = $state('');
	let chinese = $state(false);
	let romanizer = $state.raw<Romanizer | null>(null);
	let cards = $state.raw<WritingCard[]>([]);
	let index = $state(0);
	let phase = $state<'write' | 'unavailable' | 'feedback' | 'done'>('write');
	let saveError = $state('');
	let written = $state(0);
	/** When the current card was shown: a review's duration runs from here. */
	let shownAt = Date.now();
	/** Whether this visit filed anything — read on leaving, so not `$state`. */
	let filedAny = false;

	$effect(() => () => {
		if (filedAny) void syncRemotes();
	});

	$effect(() => {
		if (!browser) return;
		let cancelled = false;
		(async () => {
			const profile = await getProfile();
			if (cancelled || !profile) return;
			const tag = targetTagOf(profile);
			chinese = primarySubtag(tag) === 'zh';
			if (chinese) {
				const [session, loaded] = await Promise.all([
					writingSession(),
					loadRomanizer(tag).catch(() => null)
				]);
				if (cancelled) return;
				cards = session;
				shownAt = Date.now();
				romanizer = loaded;
				if (session.length === 0) phase = 'done';
			}
			loading = false;
		})().catch((cause) => {
			if (cancelled) return;
			loadError = cause instanceof Error ? cause.message : 'Could not open writing practice.';
			loading = false;
		});
		return () => {
			cancelled = true;
		};
	});

	const card = $derived(cards[index]);
	const parts = $derived(card ? blankedWord(card.prompt.word, card.character) : []);
	const reading = $derived(
		card ? readingInWord(romanizer, card.prompt.word, card.character) : null
	);

	async function filed(outcome: { mistakes: number; hinted: boolean }) {
		if (!card) return;
		saveError = '';
		try {
			await recordWriting({
				character: card.character,
				level: card.level,
				mistakes: outcome.mistakes,
				hinted: outcome.hinted,
				itemId: card.prompt.itemId,
				word: card.prompt.word,
				durationMs: Date.now() - shownAt
			});
			written += 1;
			filedAny = true;
		} catch (cause) {
			saveError = cause instanceof Error ? cause.message : 'Could not save that one.';
		}
		phase = 'feedback';
	}

	function next() {
		saveError = '';
		if (index + 1 >= cards.length) {
			phase = 'done';
			if (filedAny) void syncRemotes();
			return;
		}
		index += 1;
		phase = 'write';
		shownAt = Date.now();
	}
</script>

<svelte:head>
	<title>Sapling · Write characters</title>
</svelte:head>

<main class="shell shell-wide">
	<header class="topbar ll-rise">
		<BackLink href="/review" label="Back to review" />
		<div class="identity">
			<p class="eyebrow">Review</p>
			<h1>Write characters</h1>
		</div>
		{#if cards.length > 0 && phase !== 'done'}
			<p class="counter" aria-live="polite">{index + 1} / {cards.length}</p>
		{/if}
	</header>

	{#if loadError}
		<div class="card"><p class="error" role="alert">{loadError}</p></div>
	{:else if loading}
		<div class="loading"><Spinner /></div>
	{:else if !chinese}
		<section class="card">
			<p>Writing practice is for Chinese characters, so it is not available for this language.</p>
		</section>
	{:else if phase === 'done'}
		<section class="card summary ll-rise">
			{#if written > 0}
				<h2>{written} character{written === 1 ? '' : 's'} written</h2>
				<p>They come back when it is time to write them again.</p>
			{:else}
				<h2>Nothing to write right now</h2>
				<p>
					Characters come from words you have known for at least a week. Keep reviewing your words
					and they will turn up here.
				</p>
			{/if}
			<a class="btn" href="/review">Back to Review</a>
		</section>
	{:else if card}
		<div class="task">
			<section class="card prompt ll-rise">
				<p class="word" lang="zh">
					{#each parts as part, i (i)}
						{#if part.blank && phase !== 'feedback'}
							<span class="blank" aria-label="missing character">□</span>
						{:else}
							<span class:answer={part.blank}>{part.text}</span>
						{/if}
					{/each}
				</p>
				{#if reading}
					<p class="reading">{reading}</p>
				{/if}
				<p class="meaning">{card.prompt.meaning}</p>
			</section>

			{#if phase === 'write'}
				{#key index}
					<CharacterWriter
						character={card.character}
						level={card.level}
						onresult={(outcome) => void filed(outcome)}
						onunavailable={() => (phase = 'unavailable')}
					/>
				{/key}
			{:else if phase === 'unavailable'}
				<section class="card notice">
					<p>The strokes for this character could not be loaded. You may be offline.</p>
					<button type="button" class="btn btn-primary" onclick={next}>Skip</button>
				</section>
			{:else}
				<section class="card notice" aria-live="polite">
					{#if saveError}
						<p class="error" role="alert">{saveError}</p>
					{/if}
					<button type="button" class="btn btn-primary" onclick={next}>
						{index + 1 >= cards.length ? 'Finish' : 'Next'}
					</button>
				</section>
			{/if}
		</div>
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

	.topbar h1 {
		margin: 0;
		font-size: 1.55rem;
		line-height: 1.1;
	}

	.counter {
		margin: 0;
		padding: 0.3rem 0.7rem;
		border-radius: 999px;
		background: var(--primary-soft);
		color: var(--primary-strong);
		font-size: 0.85rem;
		font-weight: 700;
		white-space: nowrap;
	}

	.task {
		display: flex;
		flex-direction: column;
		gap: var(--gap);
	}

	/* Wide enough for a spread: the word opposite the pad it is written on. */
	@media (min-width: 48rem) {
		.task {
			display: grid;
			grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
			align-items: start;
		}
	}

	.prompt {
		text-align: center;
	}

	.word {
		margin: 0;
		font-size: 2.6rem;
		line-height: 1.2;
		letter-spacing: 0.08em;
	}

	.blank {
		color: var(--accent);
	}

	.answer {
		color: var(--primary-strong);
	}

	.reading {
		margin: 0.3rem 0 0;
		color: var(--accent);
		font-size: 1.1rem;
		font-weight: 600;
	}

	.meaning {
		margin: 0.4rem 0 0;
		color: var(--text-muted);
	}

	.notice,
	.summary {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.75rem;
	}

	.notice p,
	.summary p,
	.summary h2 {
		margin: 0;
	}

	.error {
		color: var(--danger);
	}
</style>
