<!-- The Text drawer: a paste or a .txt file, cut by the core and stored as it is. -->
<script lang="ts">
	import { baseName, extent, firstLine } from './compose';
	import FileSlot from './FileSlot.svelte';
	import ImportFooter from './ImportFooter.svelte';
	import { Importer, SourceCut } from './importing.svelte';

	interface Props {
		/** A written text is on its way; its arrival opens it, so an import waits. */
		busy: boolean;
	}

	let { busy }: Props = $props();

	let pasted = $state('');
	let title = $state('');
	let fileName = $state('');
	const importer = new Importer();
	const cut = new SourceCut(() => pasted);
	const segments = $derived(cut.result.segments);
	const defaultTitle = $derived(fileName || firstLine(segments));

	async function upload(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		// Cleared at once, so choosing the same file twice still fires.
		input.value = '';
		if (!file) return;
		importer.error = '';
		try {
			pasted = await file.text();
			fileName = baseName(file.name);
		} catch {
			importer.error = 'Could not read that file.';
		}
	}

	async function add() {
		const { segments } = await cut.latest();
		if (segments.length === 0) return;
		await importer.save({
			title: title.trim() || fileName || firstLine(segments) || 'Untitled',
			segments
		});
	}
</script>

<label class="field">
	<span class="label">The text</span>
	<textarea
		class="input"
		rows="8"
		placeholder="Paste an article, a song, a story…"
		disabled={importer.adding}
		bind:value={pasted}></textarea>
</label>

<div class="upload">
	<FileSlot
		label="Upload a .txt file"
		accept=".txt,text/plain"
		icon="upload"
		disabled={importer.adding}
		onchange={(event) => void upload(event)}
	/>
</div>

{#if segments.length > 0}
	<p class="count">{extent(segments)}</p>
{/if}

<ImportFooter
	bind:title
	placeholder={defaultTitle || 'Named after its first line'}
	adding={importer.adding}
	ready={!busy && segments.length > 0}
	error={importer.error}
	onimport={() => void add()}
/>

<style>
	.field {
		margin-bottom: 0.75rem;
	}

	textarea {
		min-height: 9rem;
		line-height: 1.5;
		resize: vertical;
	}

	.upload {
		margin-bottom: 0.9rem;
	}

	.count {
		margin: 0 0 0.9rem;
		font-size: 0.8rem;
		font-variant-numeric: tabular-nums;
		color: var(--text-muted);
	}
</style>
