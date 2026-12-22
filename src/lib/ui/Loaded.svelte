<!-- A `load()`'s three faces: a spinner, the error, or `children` with its data. -->
<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';

	import type { Load } from './load.svelte';
	import Spinner from './Spinner.svelte';

	let { from, children }: { from: Load<T>; children: Snippet<[T]> } = $props();
</script>

{#if from.error}
	<section class="card"><p class="error" role="alert">{from.error}</p></section>
{:else if from.data === undefined}
	<div class="loading"><Spinner /></div>
{:else}
	{@render children(from.data)}
{/if}

<style>
	.error {
		margin: 0;
	}

	.loading {
		display: grid;
		place-items: center;
		min-height: 60dvh;
	}
</style>
