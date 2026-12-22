<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		children,
		align = 'start',
		role,
		label = ''
	}: {
		children: Snippet;
		align?: 'start' | 'end';
		role?: 'radiogroup';
		label?: string;
	} = $props();
</script>

<div class="row" class:end={align === 'end'} {role} aria-label={label || undefined}>
	{@render children()}
</div>

<style>
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: 0.55rem;
	}

	.row.end {
		align-items: flex-end;
	}
</style>
