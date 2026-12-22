<script lang="ts">
	import { page } from '$app/state';

	import { DESTINATIONS, destinationOf } from './destinations';
	import AppMenu from './AppMenu.svelte';
	import Icon from './Icon.svelte';

	const current = $derived(destinationOf(page.url.pathname));
</script>

<nav class="app-nav" aria-label="Main navigation">
	<div class="inner">
		<a class="brand" href="/" aria-label="Sapling home">
			<Icon name="leaf" size="1.35rem" />
			<span>Sapling</span>
		</a>

		<div class="destinations" style:--at={current}>
			{#if current >= 0}<span class="marker"></span>{/if}
			{#each DESTINATIONS as { label, href, icon }, index (href)}
				<a class="destination" {href} aria-current={index === current ? 'page' : undefined}>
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
		backdrop-filter: blur(14px);
		view-transition-name: navigation;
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
		position: relative;
		container-type: inline-size;
		display: grid;
		grid-template-columns: repeat(5, minmax(0, 1fr));
	}

	/* One marker that moves, rather than five that light up. */
	.marker {
		position: absolute;
		top: 0.15rem;
		left: calc(10% - 1.55rem);
		width: 3.1rem;
		height: 2rem;
		border-radius: var(--leaf);
		background: var(--primary-soft);
		translate: calc(var(--at) * var(--step, 100cqw / 5)) 0;
		transition: translate 0.42s var(--ease-spring);
	}

	.destination {
		position: relative;
		display: flex;
		min-width: 0;
		min-height: 3.6rem;
		align-items: center;
		justify-content: center;
		flex-direction: column;
		gap: 0.15rem;
		border-radius: var(--radius);
		color: var(--text-muted);
		font-size: clamp(0.65rem, 3.1vw, 0.75rem);
		font-weight: 600;
		text-decoration: none;
		transition: color 0.2s ease;
	}

	.destination :global(.ico) {
		transition: scale 0.3s var(--ease-spring);
	}

	.destination:hover {
		color: var(--text);
	}

	.destination:active :global(.ico) {
		scale: 0.82;
	}

	.destination[aria-current] {
		color: var(--primary-strong);
	}

	@media (min-width: 48rem) {
		.app-nav {
			--nav-icon: 1.1rem;
			--step: 5.8rem;
			position: sticky;
			inset: 0 0 auto;
			border-top: 0;
			border-bottom: 1px solid var(--border);
		}

		.inner {
			grid-template-columns: minmax(6.2rem, 1fr) auto minmax(6.2rem, 1fr);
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
			font-size: 1.3rem;
			font-weight: 800;
			letter-spacing: -0.03em;
			text-decoration: none;
		}

		.brand :global(.ico) {
			color: var(--primary);
		}

		.destinations {
			grid-template-columns: repeat(5, var(--step));
		}

		.marker {
			top: 0;
			left: 0;
			width: var(--step);
			height: 100%;
			border-radius: 0.35rem 1.15rem;
		}

		.destination {
			min-height: 2.35rem;
			flex-direction: row;
			gap: 0.45rem;
			font-size: 0.92rem;
		}
	}

	@media (min-width: 72rem) {
		.app-nav {
			--step: 7rem;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.marker {
			transition: none;
		}
	}
</style>
