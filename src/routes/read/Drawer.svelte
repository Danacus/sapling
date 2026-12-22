<!--
  The open adder's form. The import forms stay mounted while hidden, so a
  half-filled one and a fetch in flight survive switching drawers.
-->
<script lang="ts">
	import { taskStore } from '$lib/tasks/store.svelte';
	import Icon from '$lib/ui/Icon.svelte';

	import { libraryHref, type LibraryView, type Tab } from './library';
	import TextImport from './TextImport.svelte';
	import VideoImport from './VideoImport.svelte';
	import WriteText from './WriteText.svelte';

	let { view, tag }: { view: LibraryView; tag?: string } = $props();

	const HEADINGS: Record<Tab, string> = {
		video: 'Add a video',
		text: 'Add a text',
		textbook: 'Read a textbook',
		write: 'Write one for me'
	};

	const tab = $derived(view.tab);
	/** A text being written; read from the runner, so it survives leaving and coming back. */
	const busy = $derived(taskStore.running.some((task) => task.kind === 'read-generate'));
</script>

<section id="add-drawer" class="card" hidden={!tab} aria-labelledby="add-drawer-heading">
	<div class="head">
		<h2 id="add-drawer-heading">{tab ? HEADINGS[tab] : ''}</h2>
		<a
			href={libraryHref({ ...view, tab: undefined })}
			aria-label="Close"
			data-sveltekit-replacestate
			data-sveltekit-noscroll
			data-sveltekit-keepfocus
		>
			<Icon name="close" />
		</a>
	</div>

	<div class="pane two" hidden={tab !== 'video'}><VideoImport {busy} {tag} /></div>
	<div class="pane" hidden={tab !== 'text'}><TextImport {busy} /></div>
	{#if tab === 'textbook'}
		<div class="pane">
			<p>
				Open a textbook PDF and read it as it prints with your words marked on it. Nothing is kept.
			</p>
			<a class="btn btn-primary btn-block" href="/read/pdf">Open the page viewer</a>
		</div>
	{:else if tab === 'write'}
		<div class="pane"><WriteText {busy} /></div>
	{/if}
</section>

<style>
	.card {
		max-width: none;
	}

	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
		margin: -0.4rem -0.4rem 1rem 0;
	}

	h2 {
		margin: 0;
		font-size: 1.15rem;
	}

	.head a {
		display: grid;
		place-items: center;
		width: 44px;
		height: 44px;
		border-radius: var(--radius-sm);
		color: var(--text-muted);
	}

	.head a:hover {
		background: var(--surface-alt);
		color: var(--text);
	}

	.pane {
		max-width: var(--measure);
	}

	.two {
		max-width: var(--measure-broad);
	}

	p {
		color: var(--text-muted);
		font-size: 0.85rem;
	}

	.btn {
		text-decoration: none;
	}
</style>
