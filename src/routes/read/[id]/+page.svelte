<script lang="ts">
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import { openText } from './open-text.svelte';
	import ReaderView from './ReaderView.svelte';

	const { text, vocabulary } = openText();
</script>

<svelte:head>
	<title>{text.data ? `Sapling · ${text.data.title}` : 'Sapling · Media'}</title>
</svelte:head>

{#if text.data}
	{#key text.data.id}
		<ReaderView text={text.data} {vocabulary} />
	{/key}
{:else}
	<main class="shell shell-page">
		<PageHeader title="Media" back={{ href: '/read', label: 'Back to your media' }} />
		<Loaded from={text}>
			{#snippet children()}
				<div class="card">
					<h2>This text is gone</h2>
					<p class="hint">It was deleted, here or on another device.</p>
				</div>
			{/snippet}
		</Loaded>
	</main>
{/if}
