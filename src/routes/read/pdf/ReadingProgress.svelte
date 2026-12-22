<script lang="ts">
	import Spinner from '$lib/ui/Spinner.svelte';

	import Icon from '$lib/ui/Icon.svelte';
	import { formatBytes } from '$lib/format-bytes';

	import { downloadOf } from './printed-page';
	import type { PageReader } from './page-reader.svelte';
	import StepBar from './StepBar.svelte';

	let { reader }: { reader: PageReader } = $props();

	const steps = $derived(reader.steps);
	const download = $derived(downloadOf(steps));
	const ready = $derived(steps.starting || (reader.modelsReady && !download));
</script>

<section aria-live="polite">
	<h2>Reading this page</h2>
	<div class="step">
		<p>
			{#if ready}<Icon name="check" />{:else}<Spinner />{/if}
			<strong>{ready ? 'Text reader ready' : 'Getting the text reader'}</strong>
			{#if download}
				<small>
					{formatBytes(download.done)}{download.total ? ` of ${formatBytes(download.total)}` : ''}
				</small>
			{/if}
		</p>
		{#if download && !ready}
			<StepBar label="Text reader downloaded" done={download.done} total={download.total} />
		{/if}
	</div>
	<div class="step" class:waiting={!ready}>
		<p>
			<strong>Finding the words</strong>
			{#if steps.lines}<small>{steps.lines.done} of {steps.lines.total} lines</small>{/if}
		</p>
		{#if ready}
			<StepBar label="Lines read" done={steps.lines?.done} total={steps.lines?.total} />
		{/if}
	</div>
	<p class="note">Read on your device. The page never leaves it.</p>
</section>

<style>
	section,
	.step {
		display: grid;
		gap: 0.45rem;
	}

	section {
		gap: 1rem;
	}

	h2 {
		margin: 0;
		font-size: 1.2rem;
	}

	p {
		display: flex;
		align-items: center;
		gap: 0.6rem;
		margin: 0;
		font-size: 0.95rem;
	}

	p :global(.spinner) {
		width: 1.1rem;
		height: 1.1rem;
		margin: 0;
	}

	small {
		margin-left: auto;
		color: var(--text-muted);
		font-variant-numeric: tabular-nums;
	}

	.waiting {
		opacity: 0.5;
	}

	.note {
		color: var(--text-muted);
		font-size: 0.88rem;
	}
</style>
