<!--
  The recording, or the ask for it, with the spoken line drawn on the picture.
  The box is 16:9 whatever is in it, so nothing moves when the file arrives.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import type { FollowPlayer } from './player.svelte';

	interface Props {
		player: FollowPlayer;
		fullscreen: boolean;
		onexit: () => void;
		width: number;
		caption?: Snippet;
	}

	let { player, fullscreen, onexit, width = $bindable(), caption }: Props = $props();

	function choose(event: Event) {
		const file = (event.currentTarget as HTMLInputElement).files?.[0];
		if (file) player.choose(file);
	}
</script>

<div class="stage" class:is-fs={fullscreen}>
	<div class="screen" bind:clientWidth={width}>
		{#if player.kind === 'youtube'}
			{#if player.error}
				<p class="blank">{player.error}</p>
			{:else}
				<!-- Empty: `$lib/media` puts the iframe in here and owns it. -->
				<div class="picture" {@attach player.youtube(player.videoId)}></div>
			{/if}
		{:else if player.src}
			<!-- The native fullscreen would drop the caption, so the reader has its own. -->
			<!-- svelte-ignore a11y_media_has_caption -->
			<video
				class="picture"
				src={player.src}
				controls
				controlslist="nofullscreen"
				playsinline
				ondblclick={(event) => event.preventDefault()}
				{@attach player.video}
			></video>
		{:else}
			<div class="blank">
				<p>Choose <strong>{player.fileName}</strong> to play it here.</p>
				<input
					class="input"
					type="file"
					accept="video/*,audio/*"
					aria-label="Choose the recording"
					onchange={choose}
				/>
				<p class="hint">Only its name was kept, so it is asked for on each open.</p>
			</div>
		{/if}
		{#if caption && player.playable}<p class="caption">{@render caption()}</p>{/if}
		{#if fullscreen}
			<button type="button" class="exit" title="Exit fullscreen (Esc)" onclick={onexit}>
				Exit fullscreen
			</button>
		{/if}
	</div>
</div>

<style>
	/* Sticky, so on a phone the line stays under the picture. */
	.stage {
		position: sticky;
		top: 0;
		z-index: 5;
		margin-bottom: 1rem;
		padding-block: 0.5rem;
		background: var(--surface);
	}

	.screen {
		position: relative;
		display: grid;
		width: 100%;
		aspect-ratio: 16 / 9;
	}

	/* Absolute, because WebKitGTK resolves a percentage height in here as auto. */
	.picture {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		overflow: hidden;
		border-radius: var(--radius);
		background: #000;
		object-fit: contain;
	}

	.picture :global(iframe) {
		display: block;
		width: 100%;
		height: 100%;
		border: 0;
	}

	.blank {
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: 0.6rem;
		margin: 0;
		padding: 1rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius);
		background: var(--surface-alt);
		font-size: 0.95rem;
		text-align: center;
	}

	.blank p {
		margin: 0;
		overflow-wrap: anywhere;
	}

	/* `bottom` clears the player's own control bar; a plate, not a text shadow,
	   because ruby and the underlines need a ground to read against. */
	.caption {
		position: absolute;
		left: 50%;
		bottom: 3.6rem;
		transform: translateX(-50%);
		width: max-content;
		max-width: 92%;
		margin: 0;
		padding: 0.1em 0.6em;
		border-radius: 6px;
		background: rgb(0 0 0 / 0.66);
		color: #fff;
		text-align: center;
		font-size: clamp(1rem, 2.2vw, 1.45rem);
		line-height: 1.8;
		overflow-wrap: anywhere;
		--rt: rgb(255 255 255 / 0.78);
		--w-open: rgb(255 255 255 / 0.22);
		--u-new: var(--accent);
		--u-young: color-mix(in srgb, var(--primary) 55%, var(--amber));
		--u-solid: var(--primary);
	}

	.exit {
		position: absolute;
		top: 0.75rem;
		right: 0.75rem;
		padding: 0.35rem 0.8rem;
		border: 0;
		border-radius: 6px;
		background: rgb(0 0 0 / 0.55);
		color: #fff;
		font: inherit;
		font-size: 0.85rem;
		cursor: pointer;
	}

	@media (min-width: 48rem) {
		/* The one thing in the frame that gives: its height is what is left, and
		   the ratio decides the width. */
		.stage {
			position: static;
			display: flex;
			justify-content: center;
			flex: 1 1 auto;
			min-height: 8rem;
			padding-block: 0;
		}

		.screen {
			width: auto;
			max-width: 100%;
			height: 100%;
		}
	}

	.stage.is-fs {
		position: fixed;
		inset: 0;
		z-index: 1;
		margin: 0;
		padding: 0;
		background: #000;
	}

	.is-fs .screen {
		width: 100%;
		height: 100%;
		aspect-ratio: auto;
	}

	.is-fs .picture {
		border-radius: 0;
	}

	.is-fs .caption {
		bottom: 4.2rem;
		font-size: clamp(1.25rem, 2.6vw, 2.2rem);
	}
</style>
