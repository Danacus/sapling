<!--
	Text with its reading over each token. No whitespace between tokens: it would render as
	spaces.
-->
<script lang="ts">
	import type { RomanizedToken } from '$lib/romanize';

	let {
		tokens
	}: {
		tokens: RomanizedToken[];
	} = $props();
</script>

<span class="ruby-text"
	>{#each tokens as token, index (index)}{#if token.reading}<ruby
				>{token.text}<rt>{token.reading}</rt></ruby
			>{:else}{token.text}{/if}{/each}</span
>

<style>
	.ruby-text {
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.ruby-text :global(ruby) {
		ruby-position: over;
		ruby-align: center;
		line-height: 1.9;
	}

	/* Floored: under 0.7rem the tone marks stop being distinguishable. */
	.ruby-text :global(rt) {
		font-family: var(--font);
		font-size: max(0.5em, 0.72rem);
		font-weight: 500;
		font-variation-settings: normal;
		letter-spacing: 0.02em;
		line-height: 1.2;
		color: var(--text-muted);
		user-select: none;
	}
</style>
