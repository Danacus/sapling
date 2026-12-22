<!-- One played scene. Deleting takes a second press: there is no undo. -->
<script lang="ts">
	import type { ConversationSummary } from '$lib/db';
	import { Action } from '$lib/ui/action.svelte';
	import Icon from '$lib/ui/Icon.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';

	let { scene, ondelete }: { scene: ConversationSummary; ondelete: () => Promise<void> } = $props();

	const dates = new Intl.DateTimeFormat(undefined, {
		day: 'numeric',
		month: 'short',
		year: 'numeric'
	});

	const deleting = new Action('Could not delete that conversation.');
	let confirming = $state(false);
</script>

<div class="scene">
	<a href="/converse/{scene.id}">
		<span class="title">{scene.scenario.setting}</span>
		{#if scene.scenario.goal}<span class="goal">{scene.scenario.goal}</span>{/if}
		<span class="meta">
			{#if scene.outcome}
				<span class="badge" class:achieved={scene.outcome === 'achieved'}>
					{scene.outcome === 'achieved' ? 'Goal met' : 'Ended'}
				</span>
			{/if}
			{#if scene.topic}<span class="badge topic">{scene.topic}</span>{/if}
			<span>{dates.format(scene.lastTurnAt ?? scene.createdAt)}</span>
			<span>{scene.turnCount} turn{scene.turnCount === 1 ? '' : 's'}</span>
		</span>
	</a>
	<div class="actions-row">
		{#if confirming}
			<span class="warning">Gone for good, on every device.</span>
			<button
				type="button"
				class="btn btn-danger btn-small"
				disabled={deleting.busy}
				onclick={() => void deleting.run(ondelete)}
			>
				Delete for good
			</button>
			<button
				type="button"
				class="btn btn-ghost btn-small"
				disabled={deleting.busy}
				onclick={() => (confirming = false)}
			>
				Keep it
			</button>
		{:else}
			<button type="button" class="btn btn-ghost btn-small" onclick={() => (confirming = true)}>
				<Icon name="trash" size="1rem" /> Delete
			</button>
		{/if}
		<InlineStatus status={deleting.status} message={deleting.message} />
	</div>
</div>

<style>
	.scene {
		display: grid;
		gap: 0.35rem;
		margin-bottom: 0.5rem;
	}

	a {
		display: block;
		padding: 0.85rem 1rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text);
		text-decoration: none;
	}

	a:hover {
		border-color: var(--border-strong);
		background: var(--surface-alt);
	}

	a:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}

	.title {
		display: block;
		font-family: var(--font-display);
		font-size: 1.02rem;
		font-weight: 700;
		overflow-wrap: anywhere;
	}

	.goal {
		display: block;
		margin-top: 0.2rem;
		color: var(--text-muted);
		font-size: 0.84rem;
	}

	.meta {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.3rem 0.6rem;
		margin-top: 0.3rem;
		color: var(--text-muted);
		font-size: 0.78rem;
	}

	.badge {
		padding: 0.1rem 0.45rem;
		border-radius: 999px;
		background: var(--surface-alt);
		font-size: 0.7rem;
		font-weight: 700;
	}

	.badge.topic {
		background: var(--accent-soft);
		color: var(--accent);
	}

	.badge.achieved {
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	.warning {
		color: var(--danger);
		font-size: 0.85rem;
		font-weight: 600;
	}
</style>
