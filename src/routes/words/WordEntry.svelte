<!--
  One word of the ledger, and its detail once opened. The reading always shows:
  the romanization preference is about practice, and this is a reference list.
-->
<script lang="ts">
	import { itemReadingTokens, type Romanizer } from '$lib/romanize';
	import type { KnowledgeItem } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
	import ProgressBar from '$lib/ui/ProgressBar.svelte';
	import RubyText from '$lib/ui/RubyText.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';
	import { SORTS, strengthColor, type SortKey, type WordRow } from '$lib/words/view';

	import StateTag from './StateTag.svelte';
	import WordDetail from './WordDetail.svelte';

	let {
		row,
		now,
		language,
		sort,
		romanizer,
		onchanged,
		onforgotten
	}: {
		row: WordRow;
		now: number;
		language: string | undefined;
		/** The active sort decides which number the closed row shows. */
		sort: SortKey;
		romanizer: Romanizer | null;
		onchanged: (item: KnowledgeItem) => void;
		onforgotten: (id: string) => void;
	} = $props();

	let open = $state(false);

	const reading = $derived(itemReadingTokens(row.item, romanizer));
	const by = $derived(SORTS[sort]);
	const detailId = $derived(`detail-${row.item.id}`);
</script>

<li class:open>
	<div class="entry">
		<button
			type="button"
			aria-expanded={open}
			aria-controls={detailId}
			onclick={() => (open = !open)}
		>
			<span class="caret"><Icon name="chevron" size="0.85rem" /></span>
			<span class="word">
				<span class="term" class:annotated={reading !== null}>
					{#if reading}<RubyText tokens={reading} />{:else}{row.item.term}{/if}
				</span>
				<span class="meaning">{row.item.meaning}</span>
			</span>
			<span class="readout">
				{#if 'text' in by}
					<span class="stat" class:overdue={sort === 'due' && row.due}>{by.text(row, now)}</span>
				{:else}
					<span class="bar">
						<ProgressBar
							value={row.card.strength}
							color={strengthColor(row.card.strength)}
							label={`Recall strength for ${row.item.term}`}
						/>
					</span>
				{/if}
				<StateTag state={row.card.state} />
			</span>
		</button>
		<!-- Beside the button, not in it: a button in a button is invalid. -->
		<SpeakButton text={row.item.term} lang={language} size="sm" />
	</div>

	{#if open}
		<div class="detail ll-rise" id={detailId}>
			<WordDetail item={row.item} {now} {onchanged} {onforgotten} />
		</div>
	{/if}
</li>

<style>
	li:not(:first-child) {
		border-top: 1px solid var(--border);
	}

	li.open {
		background: color-mix(in srgb, var(--surface-alt) 45%, transparent);
	}

	.entry {
		display: flex;
		align-items: center;
		gap: 0.15rem;
	}

	button {
		flex: 1 1 auto;
		min-width: 0;
		display: grid;
		grid-template-columns: 0.85rem minmax(0, 1fr);
		align-items: center;
		gap: 0.35rem 0.5rem;
		padding: 0.6rem 0.25rem;
		border: 0;
		border-radius: var(--radius-sm);
		background: none;
		color: inherit;
		font: inherit;
		text-align: left;
		cursor: pointer;
	}

	.caret {
		display: flex;
		color: var(--text-muted);
		transition: transform 0.18s ease;
	}

	button:hover .caret {
		color: var(--primary);
	}

	.open .caret {
		transform: rotate(90deg);
	}

	.word {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.term,
	.meaning {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.term {
		font-weight: 700;
	}

	/* Clipping would cut the reading off at the top of the line box. */
	.term.annotated {
		overflow: visible;
		white-space: normal;
	}

	.meaning {
		font-size: 0.85rem;
		color: var(--text-muted);
	}

	.readout {
		grid-column: 2;
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	.stat {
		font-size: 0.85rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	.overdue {
		color: color-mix(in srgb, var(--danger) 70%, var(--text));
	}

	.bar {
		width: 3.6rem;
	}

	.detail {
		margin: 0 0 0.9rem 0.55rem;
		padding-left: 0.9rem;
		border-left: 1px solid var(--border);
	}

	@media (min-width: 48rem) {
		li {
			display: contents;
		}

		button {
			grid-template-columns: 0.85rem minmax(0, 1fr) auto;
			gap: 0.5rem;
		}

		.readout {
			grid-column: auto;
			flex-direction: column;
			align-items: flex-end;
			gap: 0.2rem;
		}

		.entry {
			padding-inline: 0.4rem;
			border: 1px solid var(--border);
			border-radius: var(--radius);
			background: var(--surface);
		}

		.open .entry,
		.detail {
			border-color: var(--border-strong);
			background: color-mix(in srgb, var(--surface-alt) 45%, transparent);
		}

		.detail {
			grid-column: 1 / -1;
			margin: 0;
			padding: 0.9rem 1.1rem 1rem;
			border: 1px solid var(--border);
			border-radius: var(--radius);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.caret {
			transition: none;
		}
	}
</style>
