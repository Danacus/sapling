<script lang="ts">
	import type { FollowPlayer } from './player.svelte';

	interface Props {
		player: FollowPlayer;
		canFullscreen: boolean;
		onfullscreen: () => void;
		onread: () => void;
	}

	let { player, canFullscreen, onfullscreen, onread }: Props = $props();
</script>

{#snippet key(label: string, title: string, enabled: boolean, onclick: () => void, main = false)}
	<button
		type="button"
		class="btn {main ? 'btn-primary' : 'btn-ghost'}"
		{title}
		disabled={!player.playable || !enabled}
		{onclick}
	>
		{label}
	</button>
{/snippet}

<div class="transport">
	<div class="keys">
		{@render key('Previous line', 'Previous line (A)', player.previousLine >= 0, () =>
			player.seekTo(player.previousLine)
		)}
		{@render key('Replay line', 'Replay line (S or ←)', true, () => player.replay())}
		{@render key(
			player.paused ? 'Play' : 'Pause',
			'Play or pause (Space)',
			true,
			() => player.toggle(),
			true
		)}
		{@render key('Next line', 'Next line (D or →)', player.nextLine >= 0, () =>
			player.seekTo(player.nextLine)
		)}
	</div>
	<label title="Toggle with Q">
		<input type="checkbox" bind:checked={player.autoPause} disabled={!player.playable} />
		Stop at the end of each line
	</label>
	{#if player.hasBoth}
		<label><input type="checkbox" bind:checked={player.preferFile} /> Play from file</label>
	{/if}
	{#if canFullscreen}
		{@render key('Fullscreen', 'Fullscreen with captions (F)', true, onfullscreen)}
	{/if}
	{#if player.kind === 'youtube'}
		<p class="hint">Keys work until you click the video.</p>
	{/if}
	<button type="button" class="btn btn-ghost" onclick={onread}>Read as text</button>
</div>

<style>
	.transport {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.6rem 1rem;
		margin-top: 1.25rem;
		padding-top: 1rem;
		border-top: 1px dashed var(--border);
	}

	.keys {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
	}

	.btn {
		padding: 0.4rem 0.85rem;
		font-size: 0.82rem;
	}

	.btn-ghost {
		border-color: var(--border);
	}

	label {
		display: inline-flex;
		align-items: center;
		gap: 0.4rem;
		font-size: 0.85rem;
		color: var(--text-muted);
		cursor: pointer;
	}

	input {
		accent-color: var(--primary);
	}

	.hint {
		flex: 1 0 100%;
		margin: 0;
		font-size: 0.78rem;
	}
</style>
