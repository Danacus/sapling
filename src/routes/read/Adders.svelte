<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
	import type { IconName } from '$lib/ui/icons';

	import { libraryHref, type LibraryView, type Tab } from './library';

	let { view }: { view: LibraryView } = $props();

	const ADDERS: readonly { tab: Tab; icon: IconName; label: string; short: string }[] = [
		{ tab: 'video', icon: 'video', label: 'Video', short: 'Video' },
		{ tab: 'text', icon: 'page', label: 'Text', short: 'Text' },
		{ tab: 'textbook', icon: 'book', label: 'Textbook', short: 'Book' },
		{ tab: 'write', icon: 'pencil', label: 'Write one for me', short: 'Write' }
	];
</script>

<nav aria-label="Add to your media">
	{#each ADDERS as { tab, icon, label, short } (tab)}
		<a
			href={libraryHref({ ...view, tab: view.tab === tab ? undefined : tab })}
			aria-expanded={view.tab === tab}
			aria-controls="add-drawer"
			data-sveltekit-replacestate
			data-sveltekit-noscroll
			data-sveltekit-keepfocus
		>
			<Icon name={icon} />
			<span class="long">{label}</span>
			<span class="short">{short}</span>
		</a>
	{/each}
</nav>

<style>
	nav {
		display: grid;
		flex: 1 0 100%;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 0.5rem;
	}

	a {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.3rem;
		min-height: 44px;
		padding: 0.55rem 0.5rem;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text);
		font-size: 0.85rem;
		line-height: 1.2;
		text-decoration: none;
		transition:
			background 0.15s ease,
			border-color 0.15s ease,
			color 0.15s ease;
	}

	a:hover {
		border-color: var(--text-muted);
		background: var(--surface-alt);
	}

	a[aria-expanded='true'] {
		border-color: var(--text);
		background: var(--text);
		color: var(--text-inverse);
	}

	.long {
		display: none;
	}

	@media (min-width: 48rem) {
		nav {
			display: flex;
			flex: none;
		}

		a {
			flex-direction: row;
			gap: 0.45rem;
			padding-inline: 0.95rem;
		}

		.long {
			display: inline;
		}

		.short {
			display: none;
		}
	}
</style>
