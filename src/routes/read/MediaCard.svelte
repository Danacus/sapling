<!--
  One text on the shelf, the whole card a link: a YouTube thumbnail, a play glyph
  for a recording with no picture, or the text's opening lines.
-->
<script module lang="ts">
	const dates = new Intl.DateTimeFormat(undefined, {
		day: 'numeric',
		month: 'short',
		year: 'numeric'
	});
</script>

<script lang="ts">
	import { youtubeOf } from '$lib/media';
	import type { TextProgress } from '$lib/reading';
	import type { ReadingText } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';

	import { SOURCE_NAMES, duration, excerpt, extent, sourceOf } from './compose';
	import { isVideo } from './library';

	let { text, progress }: { text: ReadingText; progress?: TextProgress } = $props();

	const kind = $derived(sourceOf(text));
	const videoId = $derived(youtubeOf(text.media));
	const video = $derived(isVideo(text));
	const runs = $derived(video ? duration(text.segments) : undefined);
	let thumbFailed = $state(false);
	const left = $derived.by(() => {
		if (!progress) return '';
		if (progress.unknownUnique > 0) return `${progress.unknownUnique} new`;
		return progress.queuedUnique > 0 ? `${progress.queuedUnique} in review` : 'All known';
	});
</script>

<a class="media-card" href="/read/{text.id}">
	<span class="tile" class:is-text={!video}>
		{#if videoId && !thumbFailed}
			<img
				src="https://i.ytimg.com/vi/{videoId}/mqdefault.jpg"
				alt=""
				loading="lazy"
				referrerpolicy="no-referrer"
				onerror={() => (thumbFailed = true)}
			/>
		{:else if video}
			<span class="still"><Icon name="play" size="2.4rem" /></span>
		{:else}
			<span class="excerpt" aria-hidden="true">{excerpt(text.segments)}</span>
		{/if}
		<span class="badge badge-{kind}" class:on-picture={video}>{SOURCE_NAMES[kind]}</span>
		{#if runs}<span class="runs">{runs}</span>{/if}
	</span>

	<span class="title">{text.title}</span>
	<span class="meta">{extent(text.segments)} · {dates.format(text.createdAt)}</span>
	{#if progress}
		<span class="coverage" class:is-mastered={progress.band === 'mastered'}>
			<span class="track">
				<span class="known" style:width="{progress.knownRatio * 100}%"></span>
				<span class="queued" style:width="{progress.queuedRatio * 100}%"></span>
			</span>
			<span class="row">
				<strong class:is-ready={progress.band === 'ready'}>{progress.percent}% known</strong>
				<span>{left}</span>
			</span>
		</span>
	{/if}
</a>

<style>
	.media-card {
		display: flex;
		flex-direction: column;
		height: 100%;
		padding: 0.5rem 0.5rem 0.75rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text);
		text-decoration: none;
		transition:
			border-color 0.15s ease,
			background 0.15s ease;
	}

	.media-card:hover {
		border-color: var(--border-strong);
		background: var(--surface-alt);
	}

	/* What lies on a picture has fixed tones: a thumbnail is the same in either theme. */
	.tile {
		position: relative;
		display: block;
		aspect-ratio: 16 / 9;
		overflow: hidden;
		border-radius: var(--radius-sm);
		background: #333b2b;
	}

	img {
		display: block;
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.still {
		display: grid;
		place-items: center;
		width: 100%;
		height: 100%;
		color: rgb(253 251 245 / 82%);
	}

	.still :global(svg) {
		fill: currentColor;
	}

	.tile.is-text {
		background: var(--surface-alt);
	}

	.excerpt {
		display: block;
		height: 100%;
		padding: 2rem 0.7rem 0;
		font-family: var(--font-display);
		font-size: 0.78rem;
		line-height: 1.4;
		color: color-mix(in srgb, var(--text) 80%, var(--text-muted));
		overflow-wrap: anywhere;
		mask-image: linear-gradient(to bottom, #000 45%, transparent 95%);
	}

	.badge {
		position: absolute;
		top: 0.4rem;
		left: 0.4rem;
		padding: 0.1rem 0.45rem;
		border-radius: 999px;
		font-size: 0.64rem;
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
	}

	.badge-generated {
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	.badge-imported {
		background: var(--accent-soft);
		color: var(--accent);
	}

	.badge.on-picture {
		background: rgb(253 251 245 / 92%);
		color: #26301f;
	}

	.runs {
		position: absolute;
		right: 0.4rem;
		bottom: 0.4rem;
		padding: 0.05rem 0.4rem;
		border-radius: var(--radius-sm);
		background: rgb(20 24 15 / 80%);
		color: #fdfbf5;
		font-size: 0.7rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}

	.title {
		display: -webkit-box;
		margin: 0.6rem 0.2rem 0;
		overflow: hidden;
		font-family: var(--font-display);
		font-size: 0.98rem;
		font-weight: 700;
		letter-spacing: -0.01em;
		line-height: 1.25;
		overflow-wrap: anywhere;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
	}

	.meta {
		margin: 0.3rem 0.2rem 0;
		font-size: 0.75rem;
		color: var(--text-muted);
	}

	.coverage {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
		margin: auto 0.2rem 0;
		padding-top: 0.6rem;
	}

	.coverage.is-mastered {
		opacity: 0.72;
	}

	.track {
		display: flex;
		height: 4px;
		overflow: hidden;
		border-radius: 999px;
		background: var(--surface-alt);
	}

	.known {
		height: 100%;
		background: var(--primary-strong);
	}

	.queued {
		height: 100%;
		background: var(--amber);
	}

	.row {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 0.4rem;
		font-size: 0.73rem;
		font-variant-numeric: tabular-nums;
		color: var(--text-muted);
	}

	strong {
		color: var(--text);
	}

	strong.is-ready {
		color: var(--primary-strong);
	}
</style>
