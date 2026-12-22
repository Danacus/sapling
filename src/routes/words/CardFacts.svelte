<script lang="ts">
	import { isCardDue } from '$lib/srs';
	import type { CardMemory, CardStatus } from '$lib/types';
	import ProgressBar from '$lib/ui/ProgressBar.svelte';
	import {
		formatDate,
		formatDays,
		formatDue,
		formatPercent,
		formatRelative,
		strengthColor,
		TEMPLATE_LABELS,
		type WordTemplate
	} from '$lib/words/view';

	import StateTag from './StateTag.svelte';

	let {
		template,
		card,
		term,
		now,
		onstatus
	}: {
		template: WordTemplate;
		card: CardMemory | undefined;
		term: string;
		now: number;
		/** `auto` hands the card back to its template's own rule. */
		onstatus: (status: CardStatus) => void;
	} = $props();

	const facts = $derived(
		card
			? [
					{ label: 'Due', value: formatDue(card, now) },
					{ label: 'Stability', value: formatDays(card.stability) },
					{ label: 'Recall chance', value: formatPercent(card.retrievability) },
					{ label: 'Reviews', value: `${card.reviews}` },
					{ label: 'Lapses', value: `${card.lapses}` },
					{
						label: 'Last review',
						value: card.lastReview === undefined ? 'Never' : formatRelative(card.lastReview, now)
					}
				]
			: []
	);
</script>

<section aria-label={`${TEMPLATE_LABELS[template]} card`}>
	<h4>
		{TEMPLATE_LABELS[template]}
		{#if card}
			<StateTag state={card.state} />
			{#if card.leech}<StateTag state="relearning" label="Leech" />{/if}
			{#if card.status === 'suspended'}<StateTag label="Suspended" />{/if}
		{/if}
	</h4>
	{#if !card}
		<p class="hint">No card: a word needs a term and a meaning.</p>
	{:else}
		<dl>
			{#each facts as { label, value } (label)}
				<div>
					<dt class="caps">{label}</dt>
					<dd class:overdue={label === 'Due' && isCardDue(card, now)}>{value}</dd>
					{#if label === 'Due' && card.due !== undefined}
						<dd class="date">{formatDate(card.due)}</dd>
					{/if}
				</div>
			{/each}
		</dl>
		<div>
			<div class="strength">
				<span class="caps">Strength</span>
				<span>{formatPercent(card.strength)}</span>
			</div>
			<ProgressBar
				value={card.strength}
				color={strengthColor(card.strength)}
				label={`${TEMPLATE_LABELS[template]} strength for ${term}`}
			/>
		</div>
		<div class="actions-row">
			{#if card.status === 'suspended'}
				<button type="button" class="btn btn-small" onclick={() => onstatus('auto')}>
					Unsuspend
				</button>
			{:else}
				{#if !card.entered}
					<button type="button" class="btn btn-small" onclick={() => onstatus('active')}>
						Add now
					</button>
				{/if}
				<button type="button" class="btn btn-small btn-ghost" onclick={() => onstatus('suspended')}>
					Suspend
				</button>
			{/if}
		</div>
	{/if}
</section>

<style>
	section {
		display: grid;
		gap: 0.6rem;
	}

	h4 {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		margin: 0;
		font-family: var(--font-display);
		font-size: 0.95rem;
	}

	dl {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(6.2rem, 1fr));
		gap: 0.7rem 1rem;
		margin: 0;
	}

	dd {
		margin: 0.1rem 0 0;
		font-size: 0.95rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}

	dd.date {
		font-size: 0.74rem;
		font-weight: 400;
		color: var(--text-muted);
	}

	.overdue {
		color: color-mix(in srgb, var(--danger) 70%, var(--text));
	}

	.caps {
		font-size: 0.62rem;
	}

	.strength {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		margin-bottom: 0.3rem;
		font-size: 0.85rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}
</style>
