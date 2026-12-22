<script lang="ts">
	import type { WordLookup } from '../word-lookup.svelte';
	import Prose from './Prose.svelte';
	import type { Reader } from './reader.svelte';
	import Translation from './Translation.svelte';
	import type { Translations } from './translations.svelte';
	import Transport from './Transport.svelte';

	interface Props {
		reader: Reader;
		lookup: WordLookup;
		translations: Translations;
		canFullscreen: boolean;
		onfullscreen: () => void;
		ontranslate: () => void;
	}

	let { reader, lookup, translations, canFullscreen, onfullscreen, ontranslate }: Props = $props();

	const { player } = $derived(reader);
	const following = $derived(reader.following);
	const translation = $derived(following ? translations.shown(player.line) : undefined);
</script>

<!-- Context and a seek, not reading: a neighbour's words are not tappable. -->
{#snippet neighbour(line: number)}
	{#if following && line >= 0}
		<button type="button" class="neighbour" onclick={() => player.seekTo(line)}>
			{reader.segments[line].text}
		</button>
	{/if}
{/snippet}

<ul class="legend" aria-label="What the underlines mean">
	<li><span class="swatch" style:color="var(--accent)"></span>new</li>
	<li>
		<span class="swatch" style:color="color-mix(in srgb, var(--primary) 55%, var(--amber))"
		></span>growing
	</li>
	<li><span class="swatch" style:color="var(--primary)"></span>known</li>
</ul>

{@render neighbour(player.previousLine)}

<!-- With a picture to draw on, the spoken line is the caption on it instead. -->
{#if !following || !player.playable}
	<p class="prose" class:following><Prose {reader} {lookup} {translations} /></p>
{/if}

{#if following && player.line >= 0}
	{#if translation}<Translation {translation} />{/if}
	<button type="button" class="quiet" onclick={ontranslate}>
		{translation ? 'Hide translation' : 'Translate line'}
	</button>
{:else if following}
	<p class="hint">Nothing is being spoken yet — press play, or tap the line below.</p>
{/if}

{@render neighbour(player.nextLine)}

{#if following}
	<Transport {player} {canFullscreen} {onfullscreen} onread={() => void reader.setView('text')} />
{:else}
	{#if player.followable}
		<div class="foot">
			<button type="button" class="quiet" onclick={() => void reader.setView('follow')}>
				Follow the video
			</button>
		</div>
	{/if}
	<div class="foot">
		<p class="count">Page {reader.pageIndex + 1} of {reader.pageCount}</p>
		<div class="turn">
			{#if reader.pageIndex + 1 < reader.pageCount}
				<button
					type="button"
					class="btn btn-primary"
					onclick={() => void reader.turnTo(reader.pageIndex + 2)}
				>
					Next page
				</button>
			{/if}
			{#if reader.pageIndex > 0}
				<button type="button" class="quiet" onclick={() => void reader.turnTo(reader.pageIndex)}>
					Previous page
				</button>
			{/if}
		</div>
	</div>
{/if}

<style>
	.legend {
		list-style: none;
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem 1rem;
		margin: 0 0 1.25rem;
		padding: 0 0 0.85rem;
		border-bottom: 1px dashed var(--border-strong);
		font-size: 0.78rem;
		color: var(--text-muted);
	}

	.legend li {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
	}

	.swatch {
		width: 1.1rem;
		border-bottom: 2px solid currentColor;
	}

	/* 1.9, so ruby has somewhere to sit. */
	.prose {
		margin: 0;
		font-size: 1.15rem;
		line-height: 1.9;
		overflow-wrap: anywhere;
	}

	/* Room for two lines always, or everything under it twitches on every cue. */
	.prose.following {
		min-height: 3.8em;
	}

	.neighbour {
		display: block;
		width: 100%;
		margin: 0;
		padding: 0.35rem 0;
		border: 0;
		background: none;
		color: var(--text-muted);
		font: inherit;
		line-height: 1.5;
		text-align: left;
		opacity: 0.55;
		cursor: pointer;
	}

	.neighbour:hover {
		opacity: 0.9;
	}

	.foot {
		margin-top: 1.5rem;
		padding-top: 1rem;
		border-top: 1px dashed var(--border);
	}

	.count {
		margin: 0 0 0.75rem;
		font-size: 0.78rem;
		font-weight: 700;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.turn {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.75rem 1.1rem;
	}

	.quiet {
		padding: 0;
		border: 0;
		background: none;
		color: var(--text-muted);
		font: inherit;
		font-size: 0.8rem;
		text-decoration: underline dotted;
		text-underline-offset: 3px;
		cursor: pointer;
	}

	.quiet:hover {
		color: var(--text);
	}

	.quiet:focus-visible,
	.neighbour:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}
</style>
