<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
	import type { IconName } from '$lib/ui/icons';

	const DOORS: { title: string; copy: string; href: string; icon: IconName; tint: string }[] = [
		{
			title: 'Check what you know',
			copy: 'Tap the words you recognise to fill your garden quickly.',
			href: '/explore/check',
			icon: 'tiles',
			tint: 'growth'
		},
		{
			title: 'Have a conversation',
			copy: 'Talk through a scene and collect useful words from what you say.',
			href: '/converse',
			icon: 'conversation',
			tint: 'bloom'
		},
		{
			title: 'Read or watch',
			copy: 'Import a YouTube video or a text, or have one written at your level.',
			href: '/read',
			icon: 'book',
			tint: 'sky'
		},
		{
			title: 'Read a textbook',
			copy: 'Open a textbook PDF and see the words you know marked on the page.',
			href: '/read/pdf',
			icon: 'page',
			tint: 'pollen'
		},
		{
			title: 'Ask the assistant',
			copy: 'Add, look up, edit, or organise words in plain language.',
			href: '/chat',
			icon: 'chat',
			tint: 'dusk'
		}
	];
</script>

<svelte:head>
	<title>Sapling · Explore</title>
</svelte:head>

<main class="shell shell-broad">
	<header>
		<h1>Explore</h1>
		<p>
			Meet your language in context. Words you choose here become part of your garden and return
			when it is time to practise.
		</p>
	</header>

	<div class="doors">
		{#each DOORS as { title, copy, href, icon, tint } (href)}
			<a class="door {tint}" {href}>
				<span class="mark"><Icon name={icon} size="1.7rem" /></span>
				<span class="copy">
					<strong>{title}</strong>
					<span>{copy}</span>
				</span>
				<span class="arrow"><Icon name="arrow" size="1.35rem" /></span>
			</a>
		{/each}
	</div>
</main>

<style>
	.shell {
		display: flex;
		flex-direction: column;
		gap: clamp(1.5rem, 4vw, 2.5rem);
		padding-block: 2rem 4rem;
	}

	header {
		max-width: 38rem;
	}

	h1 {
		margin: 0;
		font-size: clamp(2.2rem, 8vw, 3.4rem);
		line-height: 1;
	}

	h1 + p {
		margin: 0.75rem 0 0;
		color: var(--text-muted);
		font-size: 1.02rem;
		line-height: 1.55;
	}

	.doors {
		display: grid;
		gap: var(--gap);
	}

	.door {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		gap: 1rem;
		padding: 1.35rem;
		border-radius: var(--radius-lg);
		background: var(--tint);
		color: var(--text);
		font-weight: 400;
		text-decoration: none;
		transition:
			translate 0.25s var(--ease-out),
			box-shadow 0.25s var(--ease-out);
	}

	.growth {
		--tint: var(--primary-soft);
		--ink: var(--primary-strong);
	}

	.bloom {
		--tint: var(--accent-soft);
		--ink: var(--accent);
	}

	.sky {
		--tint: var(--sky-soft);
		--ink: var(--sky);
	}

	.pollen {
		--tint: var(--warn-soft);
		--ink: color-mix(in srgb, var(--amber) 70%, var(--text));
	}

	.dusk {
		--tint: var(--surface-alt);
		--ink: var(--text);
	}

	.door:hover {
		translate: 0 -4px;
		box-shadow: var(--shadow-lift);
	}

	.mark {
		display: grid;
		place-items: center;
		border-radius: var(--leaf);
		width: 3.4rem;
		height: 3.4rem;
		background: var(--ink);
		color: var(--tint);
		transition: border-radius 0.35s var(--ease-out);
	}

	/* The leaf turns over. */
	.door:hover .mark {
		border-radius: 62% 12% 62% 12%;
	}

	.door:hover .arrow {
		translate: 5px 0;
	}

	.copy {
		display: flex;
		min-width: 0;
		flex-direction: column;
		gap: 0.25rem;
	}

	.copy strong {
		font-family: var(--font-display);
		font-size: 1.4rem;
		letter-spacing: -0.02em;
		line-height: 1.15;
	}

	.copy span {
		line-height: 1.4;
	}

	.arrow {
		display: flex;
		color: var(--ink);
		transition: translate 0.25s var(--ease-out);
	}

	/* Two, two and a full row; then three over two, on six tracks. */
	@media (min-width: 48rem) {
		.shell {
			padding-block: 3rem 5rem;
		}

		.doors {
			grid-template-columns: repeat(6, minmax(0, 1fr));
		}

		.door {
			grid-column: span 3;
			grid-template-columns: 1fr auto;
			align-content: start;
			min-height: 14rem;
		}

		.door:last-child {
			grid-column: 1 / -1;
		}

		.mark {
			grid-column: 1 / -1;
		}

		.copy {
			align-self: end;
		}
	}

	@media (min-width: 72rem) {
		.door {
			grid-column: span 2;
		}

		.door:nth-child(n + 4) {
			grid-column: span 3;
		}
	}
</style>
