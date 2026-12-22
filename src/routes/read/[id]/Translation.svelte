<script lang="ts">
	import type { Translation } from './translations.svelte';

	let { translation }: { translation: Translation } = $props();
</script>

<span class="translation" class:is-error={translation.state === 'error'} aria-live="polite">
	{translation.text}
</span>

<style>
	.translation {
		display: block;
		margin: 0.15em 0 0.55em;
		font-family: var(--font);
		font-size: 0.92rem;
		line-height: 1.5;
		color: var(--text-muted);
	}

	.is-error {
		color: var(--danger);
	}
</style>
