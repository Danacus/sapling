<!--
  The page viewer: a PDF with the learner's words marked on the page itself. The
  file stays on the device; only the page and zoom it was left at are kept.
-->
<script lang="ts">
	// Injected only while this page is mounted, and in a layer: its `:root` and
	// `.spread` rules would otherwise reach every screen after it.
	import viewerCss from 'pdfjs-dist/web/pdf_viewer.css?inline';

	import { isPdf, openPdf, type ViewerDocument } from '$lib/ocr/pdf';
	import { Action } from '$lib/ui/action.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import FileSlot from '../FileSlot.svelte';
	import { Vocabulary } from '../vocabulary.svelte';
	import Book from './Book.svelte';
	import OpenFile from './OpenFile.svelte';
	import { fileTitle } from './printed-page';

	// Raw: a proxied document could not be handed to a worker.
	let book = $state.raw<{ doc: ViewerDocument; file: File }>();
	const opening = new Action('Could not open that file.');

	const vocabulary = new Vocabulary();
	const loaded = vocabulary.load();

	$effect(() => {
		const style = document.createElement('style');
		style.textContent = `@layer pdfjs {\n${viewerCss}\n}`;
		document.head.append(style);
		return () => style.remove();
	});

	$effect(() => {
		const doc = book?.doc;
		return () => doc?.close();
	});

	async function open(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file) return;
		await opening.run(async () => {
			if (!isPdf(file)) throw new Error('That is not a PDF.');
			// The vocabulary first: which script a page is read for follows it.
			await loaded;
			book = { doc: await openPdf(file), file };
		});
	}
</script>

<svelte:head>
	<title>Sapling · {book ? fileTitle(book.file) : 'Page viewer'}</title>
</svelte:head>

{#if book}
	{#key book}
		<Book {...book} {vocabulary} error={opening.message}>
			{#snippet openFile()}<OpenFile onchange={open} />{/snippet}
		</Book>
	{/key}
{:else}
	<main class="shell shell-page">
		<PageHeader title="Open a book" back={{ href: '/read', label: 'Back to your media' }} />
		{#if opening.message}<p class="error" role="alert">{opening.message}</p>{/if}
		<p class="about">
			Open a textbook PDF. A page with real text uses it; a scan, or a page whose text is only
			drawn, is read on this device and never leaves it.
		</p>
		<FileSlot label="Open a PDF" accept="application/pdf" icon="upload" onchange={open} />
	</main>
{/if}

<style>
	.about {
		margin: 0;
		color: var(--text-muted);
	}
</style>
