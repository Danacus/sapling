<script lang="ts">
	import type { Snippet } from 'svelte';

	import TapRow from './TapRow.svelte';

	let {
		children,
		title = 'Word bank',
		label = ''
	}: {
		children: Snippet;
		title?: string;
		label?: string;
	} = $props();
</script>

<div class="bank">
	<p class="bank-label">{title}</p>
	<hr class="stitch" />
	<TapRow {label}>
		{@render children()}
	</TapRow>
</div>

<style>
	.bank {
		margin-bottom: 1.5rem;
	}

	.bank-label {
		margin: 0;
		font-size: 0.7rem;
		font-weight: 700;
		letter-spacing: 0.11em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.bank-label + .stitch {
		margin: 0.35rem 0 0.8rem;
	}
</style>
