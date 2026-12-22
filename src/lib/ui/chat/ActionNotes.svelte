<script lang="ts">
	import type { ConversationAction } from '$lib/types';

	import Icon from '../Icon.svelte';

	let { actions }: { actions: ConversationAction[] } = $props();
</script>

{#if actions.length > 0}
	<div class="actions">
		{#each actions as action, i (i)}
			<span class="chip" class:failed={!action.ok}>
				<Icon name={action.ok ? 'check' : 'close'} size="0.82rem" />
				{action.summary}
			</span>
		{/each}
	</div>
{/if}

<style>
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		margin-top: 0.6rem;
		padding-top: 0.55rem;
		border-top: 1px dashed var(--border-strong);
	}

	.chip {
		display: inline-flex;
		align-items: center;
		gap: 0.32rem;
		padding: 0.22rem 0.6rem;
		border: 1px solid color-mix(in srgb, var(--primary) 35%, transparent);
		border-radius: 999px;
		background: var(--primary-soft);
		font-size: 0.78rem;
		font-weight: 700;
		line-height: 1.35;
	}

	.chip.failed {
		border-color: color-mix(in srgb, var(--danger) 35%, transparent);
		background: color-mix(in srgb, var(--danger) 12%, transparent);
		color: var(--danger);
	}
</style>
