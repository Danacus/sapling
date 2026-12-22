<script lang="ts">
	import Icon from './Icon.svelte';

	let { status, message }: { status: 'idle' | 'saved' | 'error'; message?: string } = $props();
</script>

{#if status !== 'idle'}
	<span
		class="status"
		class:failed={status === 'error'}
		role={status === 'error' ? 'alert' : 'status'}
	>
		<Icon name={status === 'error' ? 'exclamation' : 'check'} size="1.05em" />
		{message ?? (status === 'error' ? 'Something went wrong.' : 'Saved')}
	</span>
{/if}

<style>
	.status {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		color: var(--primary-strong);
		font-size: 0.85rem;
		font-weight: 700;
		line-height: 1.35;
	}

	.failed {
		color: var(--danger);
	}
</style>
