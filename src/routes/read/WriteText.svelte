<script lang="ts">
	import { goto } from '$app/navigation';
	import { onDestroy } from 'svelte';

	import { textBrief } from '$lib/db';
	import { MAX_TOPIC_CHARS, type ReadingStyle } from '$lib/llm';
	import { startTask } from '$lib/tasks';
	import { taskStore } from '$lib/tasks/store.svelte';
	import type { TextBrief } from '$lib/types';
	import Chips from '$lib/ui/Chips.svelte';

	let { busy }: { /** A text is being written, here or before a reload. */ busy: boolean } =
		$props();

	const STYLES: readonly { id: ReadingStyle; label: string; about: string }[] = [
		{ id: 'micro-story', label: 'Micro-story', about: '~95% known · 1–2 paragraphs' },
		{ id: 'standard', label: 'Reading text', about: 'Longer · more stretch words' }
	];

	const TOPICS: Record<ReadingStyle, readonly { value: string; label: string }[]> = {
		'micro-story': [
			'A cat who runs a noodle shop',
			'Locked out in pyjamas',
			'A weird message from the future',
			'A suspiciously cheap apartment'
		].map((topic) => ({ value: topic, label: topic })),
		standard: ['A morning at the market', 'A letter from home', 'Something spooky'].map(
			(topic) => ({ value: topic, label: topic })
		)
	};

	let topic = $state('');
	let style = $state<ReadingStyle>('micro-story');
	/** What a story would be written from; a preview, so a failure shows none. */
	let brief = $state.raw<TextBrief>();

	textBrief('micro-story').then(
		(found) => (brief = found),
		() => undefined
	);

	// A finished text opens only while this is on screen.
	let left = false;
	onDestroy(() => {
		left = true;
	});

	let writing = $state<string>();
	const error = $derived(taskStore.byId(writing)?.error);

	function write(event: SubmitEvent): void {
		event.preventDefault();
		if (busy) return;
		const chosen = topic.trim();
		writing = startTask(
			'read-generate',
			{ style, ...(chosen ? { topic: chosen } : {}) },
			({ id }) => {
				if (!left) void goto(`/read/${id}`);
			}
		);
	}

	const words = (n: number) => `${n} word${n === 1 ? '' : 's'}`;
	const about = $derived.by(() => {
		if (!brief) return '';
		const { learner, knownCount, focus } = brief;
		if (learner.wordCount === 0)
			return 'Your garden is empty, so this one is written from scratch.';
		if (style === 'standard' || knownCount === 0) {
			return `Written from your ${words(learner.wordCount)}.`;
		}
		return `Built from your ${knownCount} known word${knownCount === 1 ? '' : 's'}, quietly weaving in ${words(focus.length)} you're still locking in.`;
	});
</script>

<form onsubmit={write}>
	<div class="styles" role="group" aria-label="Text style">
		{#each STYLES as { id, label, about } (id)}
			<button
				type="button"
				class="tap"
				aria-pressed={style === id}
				disabled={busy}
				onclick={() => (style = id)}
			>
				{label}
				<span>{about}</span>
			</button>
		{/each}
	</div>

	<label class="field">
		<span class="label">What about?</span>
		<input
			class="input"
			type="text"
			placeholder="Leave it blank and I'll surprise you"
			maxlength={MAX_TOPIC_CHARS}
			disabled={busy}
			bind:value={topic}
		/>
	</label>
	<Chips
		label="Example topics"
		options={TOPICS[style]}
		value={topic}
		disabled={busy}
		onchange={(example) => (topic = example)}
	/>

	<button type="submit" class="btn btn-primary btn-block" disabled={busy}>
		{busy
			? 'Writing…'
			: error
				? 'Try again'
				: style === 'micro-story'
					? 'Write a micro-story'
					: 'Generate'}
	</button>
	{#if about}<p class="hint">{about}</p>{/if}
	{#if style === 'micro-story' && brief?.focus.length}
		<p class="focus" aria-label="Words woven in">
			{#each brief.focus as word (word.term)}<span>{word.term}</span>{/each}
		</p>
	{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</form>

<style>
	.styles {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 0.6rem;
		margin-bottom: 1.1rem;
	}

	.styles button {
		padding: 0.6rem 0.8rem;
	}

	.styles button[aria-pressed='true'] {
		border-color: var(--primary);
		background: var(--primary-soft);
	}

	.styles span {
		display: block;
		color: var(--text-muted);
		font-size: 0.75rem;
		font-weight: 500;
	}

	.btn-block {
		margin-top: 1.1rem;
	}

	.focus {
		display: flex;
		flex-wrap: wrap;
		gap: 0.35rem;
		margin: 0.6rem 0 0;
	}

	.focus span {
		padding: 0.15rem 0.55rem;
		border-radius: 999px;
		background: var(--accent-soft);
		font-size: 0.8rem;
	}
</style>
