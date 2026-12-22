<script lang="ts">
	import { dictationCoversLanguage } from '$lib/asr';
	import { mediaAvailable, type CaptionsListing } from '$lib/media';
	import IconButton from '$lib/ui/IconButton.svelte';
	import Spinner from '$lib/ui/Spinner.svelte';
	import { errorMessage } from '$lib/errors';

	import FileSlot from './FileSlot.svelte';
	import { FORMAT_NAMES, clock } from './compose';
	import type { Origin, SubtitleSlot } from './subtitles.svelte';

	interface Props {
		subtitles: SubtitleSlot;
		videoId?: string;
		listing?: Promise<CaptionsListing>;
		file?: File;
		tag?: string;
		disabled: boolean;
		onretry: () => void;
	}

	let { subtitles, videoId, listing, file, tag, disabled, onretry }: Props = $props();

	const ORIGINS: Record<Origin, string> = {
		youtube: 'From YouTube',
		transcribed: 'Transcribed',
		uploaded: 'Uploaded'
	};

	const facts = $derived.by(() => {
		const { format, cues, durationMs } = subtitles.cut.result;
		return [
			...(format ? [FORMAT_NAMES[format]] : []),
			`${cues} line${cues === 1 ? '' : 's'}`,
			...(durationMs > 0 ? [clock(durationMs)] : [])
		].join(' · ');
	});

	const canTranscribe = $derived(
		Promise.all([mediaAvailable(), dictationCoversLanguage(tag)]).then((all) => all.every(Boolean))
	);

	function upload(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const chosen = input.files?.[0];
		input.value = '';
		if (chosen) void subtitles.upload(chosen);
	}
</script>

{#if subtitles.source}
	<div class="source ll-rise">
		<div class="about">
			<p class="origin">{ORIGINS[subtitles.source.origin]}</p>
			<p class="name">{subtitles.source.name}</p>
			{#if subtitles.cut.settled && !subtitles.timed}
				<p class="facts trouble">Nothing to follow in that file</p>
			{:else}
				<p class="facts">{facts}</p>
			{/if}
		</div>
		<IconButton
			icon="close"
			label="Change the subtitles"
			{disabled}
			onclick={() => subtitles.clear()}
		/>
	</div>
{:else if subtitles.waitingFor}
	<p class="status">
		<Spinner />
		{subtitles.waitingFor === 'transcribe' ? 'Transcribing…' : 'Fetching captions…'}
	</p>
{:else}
	{#if videoId && listing}
		{#await listing}
			<p class="status"><Spinner /> Looking for captions…</p>
		{:then { tracks }}
			{#if tracks.length === 0}
				<p class="hint">That video has no captions.</p>
			{:else}
				<p class="hint">The video's captions</p>
				<ul class="tracks">
					{#each tracks as track (`${track.auto}:${track.lang}:${track.name}`)}
						<li>
							<button
								type="button"
								class="track"
								{disabled}
								onclick={() => subtitles.fetchTrack(videoId, track)}
							>
								<strong>{track.name}</strong>
								<small>{track.lang}</small>
								{#if track.auto}<small class="auto">auto</small>{/if}
							</button>
						</li>
					{/each}
				</ul>
			{/if}
		{:catch cause}
			<p class="error" role="alert">
				{errorMessage(cause, 'Could not ask YouTube about that video.')}
				<button type="button" class="retry" onclick={onretry}>Try again</button>
			</p>
		{/await}
	{/if}
	<div class="own">
		{#await canTranscribe then can}
			{#if can && file && tag}
				<button
					type="button"
					class="btn btn-ghost"
					{disabled}
					onclick={() => subtitles.transcribe(file, tag)}
				>
					Transcribe the file
				</button>
			{/if}
		{/await}
		<FileSlot
			label="Upload a subtitle file"
			accept=".srt,.vtt,.json3,.json,.txt"
			icon="subtitles"
			{disabled}
			onchange={upload}
		/>
	</div>
{/if}
{#if subtitles.error}<p class="error" role="alert">{subtitles.error}</p>{/if}

<style>
	.source {
		display: flex;
		align-items: flex-start;
		gap: 0.7rem;
		margin-bottom: 0.9rem;
		padding: 0.85rem 0.9rem;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius);
		background: var(--surface-alt);
	}

	.about {
		flex: 1 1 auto;
		min-width: 0;
	}

	.about p {
		margin: 0;
	}

	.origin {
		font-size: 0.68rem;
		font-weight: 700;
		letter-spacing: 0.12em;
		text-transform: uppercase;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
	}

	.name {
		font-family: var(--font-display);
		font-weight: 700;
		line-height: 1.35;
		overflow-wrap: anywhere;
	}

	.facts {
		font-size: 0.78rem;
		font-variant-numeric: tabular-nums;
		color: var(--text-muted);
	}

	.facts.trouble {
		color: var(--danger);
		font-weight: 700;
	}

	.status {
		display: flex;
		align-items: center;
		gap: 0.6rem;
		margin: 0 0 0.9rem;
		font-size: 0.85rem;
		color: var(--text-muted);
	}

	.status :global(.spinner) {
		width: 1.1rem;
		height: 1.1rem;
		margin: 0;
	}

	.status :global(.spinner)::after {
		display: none;
	}

	.hint {
		margin: 0 0 0.45rem;
		font-size: 0.78rem;
	}

	.tracks {
		list-style: none;
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		max-height: 11rem;
		margin: 0 0 0.9rem;
		padding: 0;
		overflow-y: auto;
	}

	.track {
		display: inline-flex;
		align-items: baseline;
		gap: 0.4rem;
		padding: 0.4rem 0.8rem;
		border: 1px solid var(--border-strong);
		border-radius: 999px;
		background: var(--surface);
		color: var(--text);
		font: inherit;
		font-size: 0.85rem;
		cursor: pointer;
	}

	.track:hover:not(:disabled) {
		border-color: var(--text-muted);
		background: var(--surface-alt);
	}

	.track small {
		color: var(--text-muted);
	}

	/* Machine-written, and the difference in quality is large enough to mark. */
	.track .auto {
		padding: 0.05rem 0.4rem;
		border-radius: 999px;
		background: var(--accent-soft);
		color: var(--accent);
		font-weight: 700;
	}

	.own {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
		margin-bottom: 0.6rem;
	}

	.own > :global(.file-btn) {
		flex: 1 1 11rem;
	}

	.error {
		margin: 0 0 0.9rem;
	}

	.retry {
		margin-left: 0.4rem;
		padding: 0;
		border: none;
		background: none;
		color: inherit;
		font: inherit;
		text-decoration: underline;
		cursor: pointer;
	}
</style>
