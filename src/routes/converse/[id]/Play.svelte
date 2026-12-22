<script lang="ts">
	import { onMount, untrack } from 'svelte';

	import { sendTurn } from '$lib/llm';
	import { stopSpeaking } from '$lib/tts';
	import type { ConversationDetail } from '$lib/types';
	import Composer from '$lib/ui/chat/Composer.svelte';
	import { Sending } from '$lib/ui/chat/sending.svelte';
	import Transcript from '$lib/ui/chat/Transcript.svelte';

	import { Dictation } from './dictation.svelte';
	import LearnerLine from './LearnerLine.svelte';
	import Outcome from './Outcome.svelte';
	import Scene from './Scene.svelte';
	import TeacherLine from './TeacherLine.svelte';

	let { detail, language, tag }: { detail: ConversationDetail; language: string; tag?: string } =
		$props();

	let exchanges = $state.raw(untrack(() => detail.exchanges));
	let draft = $state('');
	let composer: Composer;

	const scenario = $derived(detail.conversation.scenario);
	/** The latest: a scene played on after its goal can end again. */
	const ending = $derived(exchanges.findLast(({ teacher }) => teacher.outcome)?.teacher);

	const sending = new Sending(async (text) => {
		const exchange = await sendTurn({ conversationId: detail.conversation.id, text });
		exchanges = [...exchanges, exchange];
	});

	const dictation = new Dictation(
		untrack(() => tag),
		{ read: () => draft, write: (text) => (draft = text), done: () => composer.focus() }
	);

	onMount(() => {
		composer.focus();
		return stopSpeaking;
	});
</script>

<Scene {scenario} achieved={ending?.outcome === 'achieved'} />

<Transcript label="Conversation with your teacher" count={exchanges.length} {sending}>
	{#each exchanges as { index, learner, teacher } (index)}
		{#if learner}<LearnerLine turn={learner} {tag} />{/if}
		<TeacherLine turn={teacher} {tag} />
	{/each}
	{#snippet after()}
		{#if ending}<Outcome {ending} complication={scenario.complication} />{/if}
	{/snippet}
</Transcript>

{#if dictation.error}<p class="error" role="alert">{dictation.error}</p>{/if}

<Composer
	bind:this={composer}
	bind:value={draft}
	label="Your reply"
	placeholder={dictation.recording ? 'Listening…' : `Reply in ${language}…`}
	busy={sending.busy}
	onsend={(text) => {
		dictation.abort();
		void sending.send(text);
	}}
>
	{#if dictation.supported}
		<button
			type="button"
			class="btn btn-ghost mic"
			class:recording={dictation.recording}
			disabled={sending.busy}
			aria-pressed={dictation.recording}
			aria-label={dictation.recording ? 'Stop dictating' : 'Dictate your reply'}
			onclick={() => dictation.toggle()}
		>
			<span aria-hidden="true">{dictation.recording ? '■' : '🎤'}</span>
		</button>
	{/if}
</Composer>

<style>
	.error {
		margin: 0;
	}

	.mic.recording {
		border-color: var(--danger);
		color: var(--danger);
		animation: pulse 1.4s ease-in-out infinite;
	}

	@keyframes pulse {
		50% {
			opacity: 0.55;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.mic.recording {
			animation: none;
		}
	}
</style>
