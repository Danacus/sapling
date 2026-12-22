<script lang="ts">
	import type { ConversationScenario } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';

	let { scenario, achieved }: { scenario: ConversationScenario; achieved: boolean } = $props();
</script>

<section class:achieved aria-label="The scene">
	<p>{scenario.setting}</p>
	<p class="roles">
		<span>You are <strong>{scenario.learnerRole}</strong>.</span>
		<span>I am <strong>{scenario.teacherRole}</strong>.</span>
	</p>
	{#if scenario.goal}
		<p class="goal">
			{#if achieved}<Icon name="check" size="0.95rem" />{/if}
			<span><strong>Goal:</strong> {scenario.goal}</span>
		</p>
	{/if}
</section>

<style>
	section {
		flex: 0 0 auto;
		max-width: var(--measure);
		padding: 0.7rem 0.9rem;
		border: 1px solid var(--border);
		border-left: 3px solid color-mix(in srgb, var(--primary) 45%, var(--border-strong));
		border-radius: var(--radius-sm);
		background: var(--surface);
	}

	p {
		margin: 0;
		font-size: 0.92rem;
		line-height: 1.45;
	}

	p.roles {
		display: flex;
		flex-wrap: wrap;
		gap: 0.15rem 0.9rem;
		margin-top: 0.35rem;
		color: var(--text-muted);
		font-size: 0.82rem;
	}

	p.goal {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		margin-top: 0.45rem;
		padding-top: 0.45rem;
		border-top: 1px dashed var(--border-strong);
		font-size: 0.86rem;
	}

	.achieved {
		border-left-color: var(--primary-strong);
	}

	.achieved .goal {
		color: var(--primary-strong);
	}
</style>
