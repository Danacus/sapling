<script lang="ts">
	import type { Snippet } from 'svelte';

	import BackLink from '$lib/ui/BackLink.svelte';
	import IconButton from '$lib/ui/IconButton.svelte';

	import { wide } from '../screen';
	import PageTurner from './PageTurner.svelte';
	import type { PdfView } from './pdf-view.svelte';
	import ZoomControls from './ZoomControls.svelte';

	interface Props {
		view: PdfView;
		title: string;
		missing?: number;
		rail: boolean;
		panel: boolean;
		openFile: Snippet;
	}

	let { view, title, missing, rail = $bindable(), panel = $bindable(), openFile }: Props = $props();
</script>

<header>
	<div class="side">
		<BackLink href="/read" label="Back to your media" />
		{#if wide.current}
			<IconButton
				icon="rail"
				label="Pages"
				title="Pages ([)"
				aria-pressed={rail}
				onclick={() => (rail = !rail)}
			/>
		{/if}
		<h1>{title}</h1>
	</div>
	{#if wide.current}
		<PageTurner {view} />
		<ZoomControls {view} />
	{/if}
	<div class="side end">
		{#if wide.current}
			<button
				type="button"
				class="words"
				aria-pressed={panel}
				title="Words on this page (])"
				onclick={() => (panel = !panel)}
			>
				Words <span>{missing ?? '…'}</span>
			</button>
		{/if}
		{@render openFile()}
	</div>
</header>

<style>
	header,
	.side {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		min-width: 0;
	}

	header {
		flex: none;
		min-height: 3rem;
		margin-bottom: 0.5rem;
	}

	.side:first-child {
		flex: 1;
	}

	h1 {
		margin: 0;
		overflow: hidden;
		font-size: 1.05rem;
		line-height: 1.2;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.words {
		display: inline-flex;
		align-items: center;
		gap: 0.45rem;
		height: 2.25rem;
		padding: 0 0.7rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: transparent;
		color: var(--text-muted);
		font: inherit;
		font-size: 0.88rem;
		font-weight: 700;
		cursor: pointer;
	}

	.words:hover,
	.words[aria-pressed='true'] {
		background: var(--surface-alt);
		color: var(--text);
	}

	.words span {
		min-width: 1.4rem;
		padding: 0.05rem 0.4rem;
		border-radius: 999px;
		background: var(--primary);
		color: var(--text-inverse);
		font-size: 0.78rem;
		font-variant-numeric: tabular-nums;
		text-align: center;
	}

	@media (min-width: 48rem) {
		header {
			gap: 1rem;
		}

		.side {
			flex: 1;
		}

		.end {
			justify-content: flex-end;
		}

		h1 {
			color: var(--text-muted);
			font-family: var(--font);
			font-size: 0.92rem;
			font-weight: 700;
		}
	}
</style>
