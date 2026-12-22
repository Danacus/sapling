<script lang="ts">
	import {
		cancelTask,
		dismissTask,
		isBusy,
		retryTask,
		type Task,
		type TaskStatus
	} from '$lib/tasks';

	import ProgressBar from './ProgressBar.svelte';
	import TaskLedger from './TaskLedger.svelte';

	let { task }: { task: Task } = $props();

	const STATUS: Record<TaskStatus, string> = {
		queued: 'Waiting',
		running: 'Running',
		done: 'Done',
		failed: 'Failed',
		cancelled: 'Cancelled'
	};

	const busy = $derived(isBusy(task));
	const progress = $derived(busy || task.steps.length === 0 ? task.progress : undefined);
	const totalMs = $derived(
		task.status === 'done' && task.startedAt !== undefined && task.finishedAt !== undefined
			? task.finishedAt - task.startedAt
			: null
	);
</script>

<li>
	<div class="head">
		<span class="title">{task.title}</span>
		<span class="status {task.status}">{STATUS[task.status]}</span>
	</div>

	{#if progress}
		<div class="progress">
			<ProgressBar
				value={progress.total > 0 ? progress.done / progress.total : 0}
				label={`${task.title} progress`}
			/>
			<span class="status">{progress.done} / {progress.total} {progress.unit ?? ''}</span>
		</div>
	{/if}
	<TaskLedger steps={task.steps} {totalMs} />

	{#if task.status === 'done' && task.summary}
		<p class="hint">{task.summary}</p>
	{:else if task.status === 'failed' && task.error}
		<p class="error" role="alert">{task.error}</p>
	{:else if task.status === 'queued'}
		<p class="hint">Waiting for the one before it.</p>
	{/if}

	<div class="actions">
		{#if busy}
			<button type="button" class="btn btn-ghost btn-small" onclick={() => cancelTask(task.id)}>
				{task.cancellable ? 'Cancel' : 'Stop watching'}
			</button>
		{:else}
			{#if task.status !== 'done'}
				<button type="button" class="btn btn-ghost btn-small" onclick={() => retryTask(task.id)}>
					Retry
				</button>
			{/if}
			<button type="button" class="btn btn-ghost btn-small" onclick={() => dismissTask(task.id)}>
				Dismiss
			</button>
		{/if}
	</div>
</li>

<style>
	li {
		padding: 0.7rem 0;
	}

	li:not(:first-child) {
		border-top: 1px solid var(--border);
	}

	.head {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 0.75rem;
	}

	.title {
		min-width: 0;
		overflow-wrap: anywhere;
		font-weight: 600;
	}

	.status {
		flex: 0 0 auto;
		font-size: 0.78rem;
		color: var(--text-muted);
		font-variant-numeric: tabular-nums;
	}

	.running {
		color: var(--primary-strong);
	}

	.failed {
		color: var(--danger);
	}

	.progress {
		display: grid;
		gap: 0.3rem;
		margin-top: 0.5rem;
	}

	.actions {
		display: flex;
		gap: 0.5rem;
		margin-top: 0.5rem;
	}
</style>
