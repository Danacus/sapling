<!-- One word, dug up for a closer look: a sheet on a phone, a dialog from 48rem. -->
<script lang="ts">
	import { maturityOf } from '$lib/challenges/serve';
	import { itemReadingTokens, type Romanizer } from '$lib/romanize';
	import type { KnowledgeItem } from '$lib/types';
	import IconButton from '$lib/ui/IconButton.svelte';
	import Plant from '$lib/ui/Plant.svelte';
	import RubyText from '$lib/ui/RubyText.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';
	import { bedLabel, plantOf } from '$lib/words/plot';
	import { formatDue, type WordRow } from '$lib/words/view';

	import WordDetail from './WordDetail.svelte';

	let {
		row,
		now,
		language,
		romanizer,
		onclose,
		onchanged,
		onforgotten
	}: {
		row: WordRow;
		now: number;
		language: string | undefined;
		romanizer: Romanizer | null;
		onclose: () => void;
		onchanged: (item: KnowledgeItem) => void;
		onforgotten: (id: string) => void;
	} = $props();

	const stage = $derived(maturityOf(row.item));
	const plant = $derived(plantOf(row.item, stage, row.card.strength));
	const standing = $derived(
		row.card.due === undefined
			? bedLabel(stage)
			: `${bedLabel(stage)} · ${row.due ? '' : 'due '}${formatDue(row.card, now)}`
	);
	const reading = $derived(itemReadingTokens(row.item, romanizer));

	function show(dialog: HTMLDialogElement) {
		dialog.showModal();
		return () => dialog.close();
	}
</script>

<!-- A click on the dialog itself is on its backdrop: the body covers the rest. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
	aria-label={row.item.term}
	{@attach show}
	{onclose}
	onclick={(event) => event.target === event.currentTarget && onclose()}
>
	<div class="body">
		<header>
			<span class="pot scenery" style:--size={plant.size}>
				<Plant species={plant.species} ink={plant.ink} />
			</span>
			<div class="word">
				<h2 lang={language}>
					{#if reading}<RubyText tokens={reading} />{:else}{row.item.term}{/if}
				</h2>
				<p>{row.item.meaning}</p>
				<p class="standing">{standing}</p>
			</div>
			<SpeakButton text={row.item.term} lang={language} />
			<IconButton icon="close" label="Close" onclick={onclose} />
		</header>
		<WordDetail item={row.item} {now} named={false} {onchanged} {onforgotten} />
	</div>
</dialog>

<style>
	dialog {
		width: 100%;
		max-width: none;
		max-height: 88dvh;
		margin: auto 0 0;
		padding: 0;
		overflow-y: auto;
		overscroll-behavior: contain;
		border: 0;
		border-radius: var(--radius-lg) var(--radius-lg) 0 0;
		background: var(--surface);
		color: var(--text);
		animation: rise 0.32s var(--ease-out);
	}

	dialog::backdrop {
		background: color-mix(in srgb, var(--shade) 55%, transparent);
	}

	@keyframes rise {
		from {
			opacity: 0;
			translate: 0 3rem;
		}
	}

	.body {
		padding: 1.1rem 1.1rem calc(1.2rem + env(safe-area-inset-bottom));
	}

	header {
		display: flex;
		align-items: flex-start;
		gap: 0.7rem;
		margin-bottom: 1.2rem;
	}

	.pot {
		flex: none;
		display: flex;
		align-items: flex-end;
		justify-content: center;
		width: 5.4rem;
		height: 6rem;
		overflow: hidden;
		border-bottom: 0.9rem solid var(--soil);
		border-radius: var(--radius);
		background: var(--air);
		font-size: calc(var(--size) * 0.78rem);
	}

	.word {
		flex: 1;
		min-width: 0;
	}

	h2 {
		margin: 0;
		font-size: 1.7rem;
		line-height: 1.2;
		overflow-wrap: anywhere;
	}

	.word p {
		margin: 0.2rem 0 0;
	}

	.standing {
		color: var(--text-muted);
		font-size: 0.88rem;
	}

	@media (min-width: 48rem) {
		dialog {
			width: min(52rem, calc(100vw - 4rem));
			margin: auto;
			border-radius: var(--radius-lg);
		}

		.body {
			padding: 1.6rem;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		dialog {
			animation: none;
		}
	}
</style>
