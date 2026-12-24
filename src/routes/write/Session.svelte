<script lang="ts">
	import { recordWriting } from '$lib/db';
	import { syncRemotes } from '$lib/remotes';
	import type { WritingCard } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import { romanizerOf } from '$lib/ui/romanizer.svelte';
	import BuildStory from '$lib/writing/BuildStory.svelte';
	import CharacterBuilder from '$lib/writing/CharacterBuilder.svelte';
	import CharacterWriter from '$lib/writing/CharacterWriter.svelte';
	import { blankedWord, readingInWord } from '$lib/writing/prompt';
	import { strokesOf } from '$lib/writing/strokes';

	let {
		cards,
		tag,
		onprogress
	}: {
		cards: WritingCard[];
		tag: string | undefined;
		onprogress: (text: string) => void;
	} = $props();

	let index = $state(0);
	let phase = $state<'write' | 'unavailable' | 'written'>('write');
	let written = $state(0);
	const saving = new Action('Could not save that one.');
	const romanizer = romanizerOf(() => tag);

	const card = $derived(cards[index]);
	const last = $derived(index + 1 >= cards.length);

	let shownAt = 0;
	let dirty = false;
	$effect(() => {
		onprogress(card ? `${index + 1} / ${cards.length}` : '');
		shownAt = Date.now();
		const upcoming = cards[index + 1];
		if (upcoming?.build) void strokesOf(upcoming.character);
		if (!card && dirty) void syncRemotes();
	});
	$effect(() => () => {
		if (dirty) void syncRemotes();
	});

	async function file(card: WritingCard, outcome: { mistakes: number; hinted: boolean }) {
		await saving.run(async () => {
			await recordWriting({
				template: card.build ? 'build' : 'write',
				character: card.character,
				level: card.level,
				mistakes: outcome.mistakes,
				hinted: outcome.hinted,
				itemId: card.prompt.itemId,
				word: card.prompt.word,
				durationMs: Date.now() - shownAt
			});
			written += 1;
			dirty = true;
		});
		phase = 'written';
	}

	function next() {
		saving.clear();
		index += 1;
		phase = 'write';
	}
</script>

{#snippet onward()}
	<div class="actions-row">
		<button type="button" class="btn btn-primary" onclick={next}>
			{phase === 'unavailable' ? 'Skip' : last ? 'Finish' : 'Next'}
		</button>
		<InlineStatus status={saving.status} message={saving.message} />
	</div>
{/snippet}

{#if !card}
	<section class="card done ll-rise">
		{#if written > 0}
			<h2>{written} character{written === 1 ? '' : 's'} done</h2>
			<p>They come back when it is time to see them again.</p>
		{:else}
			<h2>No characters right now</h2>
			<p>
				Characters come from words you have known for at least a week. Keep reviewing your words and
				they will turn up here.
			</p>
		{/if}
		<a class="btn" href="/review">Back to Review</a>
	</section>
{:else}
	{@const { word, meaning } = card.prompt}
	{@const reading = readingInWord(romanizer.current, word, card.character)}
	<div class="spread">
		<section class="card prompt ll-rise">
			<p class="word" lang={tag}>
				{#each blankedWord(word, card.character) as part, i (i)}
					{#if part.blank && phase !== 'written'}
						<span class="blank" role="img" aria-label="missing character">□</span>
					{:else}
						<span class:answer={part.blank}>{part.text}</span>
					{/if}
				{/each}
			</p>
			{#if reading}<p class="reading">{reading}</p>{/if}
			<p class="meaning">{meaning}</p>
		</section>

		{#if card.build}
			{@const build = card.build}
			{#key index}
				<CharacterBuilder
					character={card.character}
					{build}
					{tag}
					onresult={(outcome) => void file(card, outcome)}
				>
					<BuildStory {build} character={card.character} {reading} {tag} />
					{@render onward()}
				</CharacterBuilder>
			{/key}
		{:else if phase === 'write'}
			{#key index}
				<CharacterWriter
					character={card.character}
					level={card.level}
					onresult={(outcome) => void file(card, outcome)}
					onunavailable={() => (phase = 'unavailable')}
				/>
			{/key}
		{:else}
			<section class="card" aria-live="polite">
				{#if phase === 'unavailable'}
					<p>The strokes for this character could not be loaded. You may be offline.</p>
				{/if}
				{@render onward()}
			</section>
		{/if}
	</div>
{/if}

<style>
	.done {
		max-width: none;
	}

	.prompt {
		text-align: center;
	}

	.prompt p {
		margin: 0;
	}

	.word {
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

	.prompt .reading {
		margin-block: 0.3rem 0.4rem;
		color: var(--accent);
		font-size: 1.1rem;
		font-weight: 600;
	}

	.meaning {
		color: var(--text-muted);
	}
</style>
