<!--
	Tap the words you recognise in a proposed grid; the share tapped steers the next one.
	`?mode=starter` offers a topic's first words instead.
-->
<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';

	import { page } from '$app/state';
	import { addWords, getProfile } from '$lib/db';
	import { wordGrid, type NewWord } from '$lib/llm';
	import { errorMessage } from '$lib/errors';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import Start from './Start.svelte';
	import WordGrid from './WordGrid.svelte';

	const starter = $derived(page.url.searchParams.get('mode') === 'starter');

	const profile = load(getProfile, 'Could not open your words.');

	/** Everything shown this run: never offered again. */
	let shown: NewWord[] = [];

	let phase = $state<'start' | 'grid' | 'done'>('start');
	let topic = $state('');
	let grid = $state.raw<NewWord[]>([]);
	const selected = new SvelteSet<number>();
	/** Added already, so no longer untappable. */
	const sent = new SvelteSet<number>();
	let busy = $state(false);
	let error = $state('');
	let added = $state(0);

	async function attempt(work: () => Promise<void>) {
		if (busy) return;
		busy = true;
		error = '';
		try {
			await work();
		} catch (cause) {
			error = errorMessage(cause, 'Something went wrong. Try again.');
		} finally {
			busy = false;
		}
	}

	async function showGrid() {
		const next = await wordGrid({
			shown,
			...(starter ? { topic } : {}),
			...(grid.length ? { last: { shown: grid.length, tapped: selected.size } } : {})
		});
		grid = next;
		shown = [...shown, ...next];
		sent.clear();
		selected.clear();
		if (starter) next.forEach((_, i) => selected.add(i));
		phase = 'grid';
	}

	/** Adds the selected words not yet sent, and counts what was actually added. */
	async function addSelected() {
		const pending = [...selected].filter((i) => !sent.has(i)).sort((a, b) => a - b);
		if (pending.length === 0) return;
		const chosen = pending.map((i) => grid[i]);
		const outcome = await addWords(chosen);
		added += outcome.added.length;
		for (const i of pending) sent.add(i);
	}

	const next = () =>
		attempt(async () => {
			await addSelected();
			await showGrid();
		});

	const finish = () =>
		attempt(async () => {
			await addSelected();
			phase = 'done';
		});
</script>

<svelte:head>
	<title>Sapling · Check what you know</title>
</svelte:head>

<main class="shell shell-broad shell-page">
	<PageHeader
		title={starter ? 'Start with a topic' : 'Check what you know'}
		eyebrow="Explore"
		back={{ href: '/explore', label: 'Back to explore' }}
	>
		{#if added > 0 && phase === 'grid'}
			<p class="counter" aria-live="polite">{added} added</p>
		{/if}
	</PageHeader>

	<Loaded from={profile}>
		{#snippet children()}
			{#if phase === 'start'}
				<Start
					{starter}
					{busy}
					{error}
					bind:topic
					onstart={() => attempt(showGrid)}
					onswitch={() => (error = '')}
				/>
			{:else if phase === 'grid'}
				<p class="hint">
					{starter
						? `Words for “${topic.trim()}”. Untap any you don't want.`
						: 'Tap the words you recognise.'}
				</p>
				<WordGrid
					words={grid}
					{selected}
					{sent}
					{busy}
					ontoggle={(i) => (selected.has(i) ? selected.delete(i) : selected.add(i))}
				/>
				{#if error}<p class="error" role="alert">{error}</p>{/if}
				<div class="actions-row">
					<button
						type="button"
						class="btn btn-primary"
						disabled={busy}
						onclick={() => (starter ? finish() : next())}
					>
						{starter ? 'Add these' : busy ? 'Fetching words…' : error ? 'Try again' : 'Next'}
					</button>
					<button
						type="button"
						class="btn"
						disabled={busy}
						onclick={() => (starter ? next() : finish())}
					>
						{!starter ? 'Done' : busy ? 'Fetching words…' : 'More on this topic'}
					</button>
				</div>
				<p class="hint">Selected words join your garden each time you move on.</p>
			{:else}
				<section class="card ll-rise">
					<h2>{added} word{added === 1 ? '' : 's'} added</h2>
					<p>
						{added > 0
							? 'They are in your garden now and will come back when it is time to practise.'
							: 'Nothing new this time. Your garden is as you left it.'}
					</p>
					<div class="actions-row">
						{#if added > 0}<a class="btn btn-primary" href="/learn">Practice now</a>{/if}
						<a class="btn" href="/explore">Back to Explore</a>
					</div>
				</section>
			{/if}
		{/snippet}
	</Loaded>
</main>

<style>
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

	.hint {
		margin: 0;
	}

	.actions-row {
		max-width: var(--measure);
	}

	.actions-row > button {
		flex: 1 1 10rem;
	}

	section p {
		color: var(--text-muted);
	}
</style>
