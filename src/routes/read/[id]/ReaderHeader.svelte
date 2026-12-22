<script module lang="ts">
	const dates = new Intl.DateTimeFormat(undefined, {
		day: 'numeric',
		month: 'short',
		year: 'numeric'
	});
</script>

<script lang="ts">
	import { ttsAvailable } from '$lib/tts';
	import BackLink from '$lib/ui/BackLink.svelte';

	import type { ReadAloud } from './read-aloud.svelte';
	import type { Reader } from './reader.svelte';

	interface Props {
		reader: Reader;
		panel?: 'delete' | 'recording';
		lang?: string;
		aloud: ReadAloud;
		translated: boolean;
		ontranslate: () => void;
		onpanel: (panel: 'delete' | 'recording') => void;
	}

	let { reader, panel, lang, aloud, translated, ontranslate, onpanel }: Props = $props();

	const canSpeak = $derived(ttsAvailable(lang));

	function listen() {
		if (aloud.playing) return aloud.stop();
		const { start, end } = reader.range;
		void aloud.start(
			reader.pieces.slice(start, end).map((piece) => piece.text),
			lang
		);
	}
</script>

<header class="spread-full ll-rise">
	<BackLink href="/read" label="Back to your media" />
	<div class="identity">
		<p class="eyebrow">
			{reader.text.source === 'generated' ? 'Written for you' : 'You imported this'} · {dates.format(
				reader.text.createdAt
			)}
		</p>
		<h1>{reader.title}</h1>
	</div>
	<div class="tools">
		<!-- Not while following: the recording is the audio, and the line has its own Translate. -->
		{#if !reader.following}
			<button
				type="button"
				class="btn btn-ghost"
				aria-pressed={aloud.playing}
				disabled={!canSpeak}
				title={canSpeak ? 'Read this page aloud' : 'Speech is off — see Settings'}
				onclick={listen}
			>
				{aloud.playing ? 'Stop' : 'Listen'}
			</button>
			<button type="button" class="btn btn-ghost" aria-pressed={translated} onclick={ontranslate}>
				{translated ? 'Hide translation' : 'Translate'}
			</button>
		{/if}
		<a class="btn btn-ghost" href={`/read/${reader.text.id}/words`}>Words</a>
		{#if reader.player.timed}
			<button
				type="button"
				class="btn btn-ghost"
				aria-pressed={panel === 'recording'}
				onclick={() => onpanel('recording')}
			>
				Recording
			</button>
		{/if}
		<button
			type="button"
			class="btn btn-ghost"
			aria-pressed={panel === 'delete'}
			onclick={() => onpanel('delete')}
		>
			Delete
		</button>
	</div>
</header>

<style>
	header,
	.tools {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.75rem;
	}

	.tools {
		gap: 0.4rem;
	}

	.identity {
		flex: 1 1 12rem;
		min-width: 0;
	}

	.eyebrow {
		margin: 0 0 0.1rem;
		font-size: 0.7rem;
		font-weight: 700;
		letter-spacing: 0.12em;
		text-transform: uppercase;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
	}

	h1 {
		margin: 0;
		font-size: 1.45rem;
		line-height: 1.15;
		overflow-wrap: anywhere;
	}

	.btn {
		padding: 0.4rem 0.85rem;
		border-color: var(--border);
		font-size: 0.82rem;
		text-decoration: none;
	}

	.btn[aria-pressed='true'] {
		border-color: var(--border-strong);
		background: var(--surface-alt);
	}
</style>
