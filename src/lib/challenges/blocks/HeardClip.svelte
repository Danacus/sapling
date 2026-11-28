<!--
  "Heard in": one subtitle cue of an imported video, named by its video and
  played on request (`ClipStage`). The caller hides it when `onfail` fires.
-->
<script lang="ts">
	import type { RomanizedToken } from '$lib/romanize';
	import type { Clip } from '$lib/types';
	import RubyText from '$lib/ui/RubyText.svelte';

	import ClipStage from './ClipStage.svelte';

	let {
		clip,
		showText = false,
		tokens,
		lang,
		onfail
	}: {
		clip: Clip;
		/** Print the cue's own line above the stage. */
		showText?: boolean;
		/** The line romanized, drawn as ruby; the bare line without. */
		tokens?: RomanizedToken[] | null;
		/** The cue's language, for its line. */
		lang?: string;
		onfail?: () => void;
	} = $props();
</script>

<p class="title">Heard in: <span>{clip.title}</span></p>
{#if showText}
	<p class="cue" {lang}>
		{#if tokens}<RubyText {tokens} />{:else}{clip.text}{/if}
	</p>
{/if}
<ClipStage videoId={clip.videoId} start={clip.start} end={clip.end} {onfail} />

<style>
	.title {
		margin: 0 0 0.4rem;
		font-size: 0.8rem;
		color: var(--text-muted);
		overflow-wrap: anywhere;
	}

	.title span {
		color: var(--text);
		font-weight: 700;
	}

	.cue {
		margin: 0 0 0.5rem;
		font-size: 1.05rem;
		line-height: 1.5;
	}
</style>
