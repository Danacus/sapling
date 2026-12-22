<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
	import type { IconName } from '$lib/ui/icons';

	const DOORS: { title: string; copy: string; href: string; icon: IconName }[] = [
		{
			title: 'Check what you know',
			copy: 'Tap the words you recognise to fill your garden quickly.',
			href: '/explore/check',
			icon: 'tiles'
		},
		{
			title: 'Have a conversation',
			copy: 'Talk through a scene and collect useful words from what you say.',
			href: '/converse',
			icon: 'conversation'
		},
		{
			title: 'Read or watch',
			copy: 'Import a YouTube video or a text, or have one written at your level.',
			href: '/read',
			icon: 'book'
		},
		{
			title: 'Read a textbook',
			copy: 'Open a textbook PDF and see the words you know marked on the page.',
			href: '/read/pdf',
			icon: 'page'
		},
		{
			title: 'Ask the assistant',
			copy: 'Add, look up, edit, or organise words in plain language.',
			href: '/chat',
			icon: 'chat'
		}
	];
</script>

<svelte:head>
	<title>Sapling · Explore</title>
</svelte:head>

<main class="shell shell-broad">
	<header class="ll-rise">
		<p class="eyebrow">Find something new</p>
		<h1>Explore</h1>
		<p>
			Meet your language in context. Words you choose here become part of your garden and return
			when it is time to practise.
		</p>
	</header>

	<div class="doors">
		{#each DOORS as { title, copy, href, icon }, index (href)}
			<a class="card door ll-rise" style:animation-delay={`${100 + index * 60}ms`} {href}>
				<span class="mark"><Icon name={icon} size="1.35rem" /></span>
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
		max-width: none;
		padding: 1.35rem;
		color: var(--text);
		font-weight: 400;
		text-decoration: none;
	}

	.door:hover {
		border-color: var(--border-strong);
		box-shadow: 0 14px 34px rgb(60 50 20 / 14%);
	}

	.mark {
		display: grid;
		place-items: center;
		width: 3rem;
		height: 3rem;
		border-radius: var(--radius);
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	.copy {
		display: flex;
		min-width: 0;
		flex-direction: column;
		gap: 0.25rem;
	}

	.copy strong {
		font-family: var(--font-display);
		font-size: 1.2rem;
	}

	.copy span {
		color: var(--text-muted);
		line-height: 1.4;
	}

	.arrow {
		display: flex;
		color: var(--accent);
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
