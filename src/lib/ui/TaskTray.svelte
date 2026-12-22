<script lang="ts">
	import { fly } from 'svelte/transition';

	import { dismissTask } from '$lib/tasks';
	import { taskStore } from '$lib/tasks/store.svelte';

	import Icon from './Icon.svelte';
	import IconButton from './IconButton.svelte';
	import { motionMs } from './motion';
	import TaskCard from './TaskCard.svelte';

	let open = $state(false);

	const tasks = $derived(taskStore.tasks);
	const running = $derived(taskStore.running.length);
	const failed = $derived(tasks.filter((task) => task.status === 'failed').length);

	function clearSettled() {
		if (running === 0) open = false;
		for (const task of tasks) {
			if (task.status !== 'queued' && task.status !== 'running') dismissTask(task.id);
		}
	}
</script>

<svelte:window
	onkeydown={(event) => {
		if (event.key !== 'Escape' || !open) return;
		open = false;
		event.stopPropagation();
	}}
/>

{#if tasks.length > 0 && !taskStore.hidden}
	<div class="tray">
		{#if open}
			<section
				class="panel"
				aria-label="Background tasks"
				transition:fly={{ y: 16, duration: motionMs(200) }}
			>
				<header>
					<h2>Background tasks</h2>
					{#if running < tasks.length}
						<button type="button" class="btn btn-ghost btn-small" onclick={clearSettled}>
							Clear
						</button>
					{/if}
					<IconButton icon="close" label="Close" onclick={() => (open = false)} />
				</header>
				<ul>
					{#each tasks.toReversed() as task (task.id)}
						<TaskCard {task} />
					{/each}
				</ul>
			</section>
		{/if}

		<button
			type="button"
			class="pill"
			class:busy={running > 0}
			class:trouble={running === 0 && failed > 0}
			aria-expanded={open}
			aria-label={running > 0
				? `${running} background task${running === 1 ? '' : 's'} running`
				: 'Background tasks'}
			onclick={() => (open = !open)}
		>
			{#if running > 0}
				<span class="turning" aria-hidden="true"></span>
				{running} running
			{:else if failed > 0}
				<Icon name="exclamation" size="1rem" />
				{failed} failed
			{:else}
				<Icon name="check" size="1rem" />
				Done
			{/if}
		</button>
	</div>
{/if}

<style>
	/* Over the route sheets (20), under a modal (30). */
	.tray {
		position: fixed;
		right: var(--gutter);
		bottom: calc(var(--gutter) + env(safe-area-inset-bottom, 0px));
		z-index: 25;
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 0.6rem;
		max-width: calc(100vw - 2 * var(--gutter));
	}

	.pill {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;
		padding: 0.5rem 0.9rem;
		border: 1px solid var(--border-strong);
		border-radius: 999px;
		background: var(--surface);
		color: var(--text);
		font: inherit;
		font-size: 0.84rem;
		font-weight: 600;
		box-shadow: var(--shadow);
		cursor: pointer;
	}

	.pill.busy {
		color: var(--primary-strong);
	}

	.pill.trouble {
		color: var(--danger);
	}

	.turning {
		width: 0.8rem;
		height: 0.8rem;
		border: 2px solid var(--border);
		border-top-color: var(--primary);
		border-radius: 50%;
		animation: turn 0.8s linear infinite;
	}

	@keyframes turn {
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.turning {
			animation-duration: 2.4s;
		}
	}

	.panel {
		position: fixed;
		inset: auto 0 0;
		z-index: 25;
		max-height: min(70dvh, 32rem);
		display: flex;
		flex-direction: column;
		border-top: 1px solid var(--border-strong);
		border-radius: var(--radius-lg) var(--radius-lg) 0 0;
		background: var(--surface);
		box-shadow: var(--shadow);
		padding-bottom: env(safe-area-inset-bottom, 0px);
	}

	header {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		padding: 0.8rem var(--gutter) 0.5rem;
	}

	h2 {
		margin: 0 auto 0 0;
		font-size: 0.95rem;
	}

	ul {
		min-height: 0;
		margin: 0;
		padding: 0 var(--gutter) 0.8rem;
		list-style: none;
		overflow-y: auto;
	}

	@media (min-width: 48rem) {
		.panel {
			position: static;
			width: 24rem;
			max-width: 100%;
			border: 1px solid var(--border-strong);
			border-radius: var(--radius-lg);
			padding-bottom: 0;
		}
	}
</style>
