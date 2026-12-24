<!--
  An opened word: its cards side by side, then forgetting it, which has no undo
  and so takes a second press.
-->
<script lang="ts">
	import { deleteItem, getItem, setCardStatus } from '$lib/db';
	import type { CardStatus, KnowledgeItem } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import { balanceColumns } from '$lib/ui/balance';
	import Icon from '$lib/ui/Icon.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import { formatDate, formatRelative, templatesOf, type WordTemplate } from '$lib/words/view';

	import CardFacts from './CardFacts.svelte';

	let {
		item,
		now,
		named = true,
		onchanged,
		onforgotten
	}: {
		item: KnowledgeItem;
		now: number;
		/** Off where what holds it already says the word. */
		named?: boolean;
		onchanged: (item: KnowledgeItem) => void;
		onforgotten: (id: string) => void;
	} = $props();

	let confirming = $state(false);
	const changing = new Action('Could not change that card.');
	const forgetting = new Action('Could not delete that word.');

	const setStatus = (template: WordTemplate, status: CardStatus) =>
		changing.run(async () => {
			await setCardStatus(`${template}:${item.id}`, status);
			const fresh = await getItem(item.id);
			if (fresh) onchanged(fresh);
		});

	const forget = () =>
		forgetting.run(async () => {
			await deleteItem(item.id);
			onforgotten(item.id);
		});
</script>

<!-- Two notes can open under one row of the grid, so there each is named. -->
{#if named}<h3>{item.term}</h3>{/if}

<div class="spread-flow" use:balanceColumns>
	{#each templatesOf([item]) as template (template)}
		<CardFacts
			{template}
			card={item.cards?.[template]}
			{now}
			term={item.term}
			onstatus={(status) => void setStatus(template, status)}
		/>
	{/each}

	<div>
		<p class="seen">
			First seen {formatRelative(item.introducedAt, now)} · {formatDate(item.introducedAt)}
		</p>
		{#if item.notes}<p class="notes">{item.notes}</p>{/if}
		<InlineStatus status={changing.status} message={changing.message} />
	</div>
</div>

<div class="forget">
	{#if confirming}
		<p>Forgetting “{item.term}” removes its progress and review history. There is no undo.</p>
		<div class="actions-row">
			<button
				type="button"
				class="btn btn-small btn-danger"
				disabled={forgetting.busy}
				onclick={forget}
			>
				Forget for good
			</button>
			<button type="button" class="btn btn-small btn-ghost" onclick={() => (confirming = false)}>
				Keep it
			</button>
			<InlineStatus status={forgetting.status} message={forgetting.message} />
		</div>
	{:else}
		<button type="button" class="btn btn-small btn-ghost" onclick={() => (confirming = true)}>
			<Icon name="trash" size="1rem" />
			Forget this word
		</button>
	{/if}
</div>

<style>
	h3 {
		display: none;
	}

	.spread-flow {
		--gap: 1rem;
	}

	.seen {
		margin: 0;
		font-size: 0.74rem;
		color: var(--text-muted);
	}

	.notes {
		max-width: var(--measure);
		margin: 0.5rem 0 0;
		padding: 0.55rem 0.7rem;
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--accent-soft) 55%, transparent);
		font-size: 0.88rem;
	}

	.forget {
		margin-top: 1rem;
		padding-top: 0.75rem;
		border-top: 1px solid var(--border);
	}

	.forget p {
		max-width: var(--measure);
		margin: 0 0 0.6rem;
		font-size: 0.85rem;
		font-weight: 600;
		color: var(--danger);
	}

	@media (min-width: 48rem) {
		h3 {
			display: block;
			margin-bottom: 0.7rem;
			font-size: 1.15rem;
		}
	}
</style>
