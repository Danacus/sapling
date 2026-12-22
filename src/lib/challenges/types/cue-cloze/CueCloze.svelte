<!--
	One of the learner's own subtitle cues. It has no translation, so the hint is the word's
	meaning.
-->
<script lang="ts">
	import type { ChallengeProps } from '$lib/challenges/props';
	import ClozeForm from '$lib/challenges/blocks/ClozeForm.svelte';

	let {
		challenge,
		screen,
		graded,
		onanswer,
		targetLanguageTag,
		tokenize = null
	}: ChallengeProps<'cue-cloze'> = $props();
</script>

<ClozeForm
	challenge={{ ...challenge, hint: challenge.meaningHint }}
	{screen}
	{graded}
	{onanswer}
	{targetLanguageTag}
	{tokenize}
/>
