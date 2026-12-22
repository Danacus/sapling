<!--
	One target-language string: per-token ruby, or plain text with its stored reading under it.
-->
<script lang="ts">
	import type { RomanizedToken } from '$lib/romanize';
	import RubyText from '$lib/ui/RubyText.svelte';

	let {
		text,
		reading = '',
		tokens = null
	}: {
		text: string;
		reading?: string;
		tokens?: RomanizedToken[] | null;
	} = $props();
</script>

{#if tokens && tokens.length > 0}
	<RubyText {tokens} />
{:else}
	<span>{text}</span>
	{#if reading !== ''}<span class="rom">{reading}</span>{/if}
{/if}
