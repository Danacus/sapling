<script lang="ts">
	import { page } from '$app/state';

	import AppMenu from './AppMenu.svelte';
	import Icon from './Icon.svelte';
	import type { IconName } from './icons';

	/** `owns` says which paths light a destination up. */
	const DESTINATIONS: { label: string; href: string; icon: IconName; owns: RegExp }[] = [
		{ label: 'Today', href: '/', icon: 'home', owns: /^\/($|activity)/ },
		{ label: 'Review', href: '/review', icon: 'cards', owns: /^\/(review|write)/ },
		{ label: 'Practice', href: '/learn', icon: 'sheet', owns: /^\/learn/ },
		{
			label: 'Explore',
			href: '/explore',
			icon: 'compass',
			owns: /^\/(explore|read|converse|chat)/
		},
		{ label: 'Garden', href: '/words', icon: 'leaf', owns: /^\/words/ }
	];
</script>

<nav class="app-nav" aria-label="Main navigation">
	<div class="inner">
		<a class="brand" href="/" aria-label="Sapling home">
			<Icon name="leaf" size="1.35rem" />
			<span>Sapling</span>
		</a>

		<div class="destinations">
			{#each DESTINATIONS as { label, href, icon, owns } (href)}
				<a
					class="destination"
					{href}
					aria-current={owns.test(page.url.pathname) ? 'page' : undefined}
				>
					<Icon name={icon} size="var(--nav-icon)" />
					<span>{label}</span>
				</a>
			{/each}
		</div>

		<AppMenu />
	</div>
</nav>

<style>
	.app-nav {
		--nav-icon: 1.35rem;
		position: fixed;
		z-index: 20;
		inset: auto 0 0;
		border-top: 1px solid var(--border);
		background: color-mix(in srgb, var(--surface) 94%, transparent);
		box-shadow: 0 -8px 24px rgb(38 48 31 / 8%);
		backdrop-filter: blur(14px);
	}

	.inner {
		display: grid;
		grid-template-columns: minmax(0, 4fr) minmax(0, 1fr);
		width: 100%;
		max-width: var(--measure-full);
		margin-inline: auto;
		padding: 0.35rem max(var(--gutter), env(safe-area-inset-right))
			calc(0.35rem + env(safe-area-inset-bottom)) max(var(--gutter), env(safe-area-inset-left));
	}

	.brand {
		display: none;
	}

	.destinations {
		display: grid;
		grid-template-columns: repeat(5, minmax(0, 1fr));
		gap: 0.2rem;
	}

	.destination {
		display: flex;
		min-width: 0;
		min-height: 3.6rem;
		align-items: center;
		justify-content: center;
		flex-direction: column;
		gap: 0.15rem;
		border-radius: var(--radius);
		color: var(--text-muted);
		font-size: 0.69rem;
		text-decoration: none;
	}

	.destination[aria-current] {
		background: color-mix(in srgb, var(--primary-soft) 70%, transparent);
		color: var(--primary-strong);
	}

	@media (min-width: 48rem) {
		.app-nav {
			--nav-icon: 1rem;
			position: sticky;
			inset: 0 0 auto;
			border-top: 0;
			border-bottom: 1px solid var(--border);
			box-shadow: 0 6px 24px rgb(38 48 31 / 5%);
		}

		.inner {
			grid-template-columns: minmax(8rem, 1fr) auto minmax(8rem, 1fr);
			align-items: center;
			gap: 1rem;
			padding-block: 0.55rem;
		}

		.brand {
			display: inline-flex;
			width: fit-content;
			align-items: center;
			gap: 0.45rem;
			color: var(--text);
			font-family: var(--font-display);
			font-size: 1.05rem;
			text-decoration: none;
		}

		.brand :global(.ico) {
			color: var(--primary);
		}

		.destinations {
			display: flex;
			padding: 0.2rem;
			border: 1px solid var(--border);
			border-radius: calc(var(--radius) + 2px);
			background: color-mix(in srgb, var(--bg) 65%, var(--surface));
		}

		.destination {
			min-height: 2.35rem;
			padding: 0.25rem 0.8rem;
			flex-direction: row;
			gap: 0.4rem;
			font-size: 0.82rem;
		}
	}
</style>
