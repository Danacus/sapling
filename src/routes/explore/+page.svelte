<script lang="ts">
	import { browser } from '$app/environment';

	import { getProfile } from '$lib/db';
	import { primarySubtag, targetTagOf } from '$lib/text';

	const DOORS = [
		{
			title: 'Check what you know',
			copy: 'Tap the words you recognise to fill your garden quickly.',
			href: '/explore/check',
			kind: 'check'
		},
		{
			title: 'Have a conversation',
			copy: 'Talk through a scene and collect useful words from what you say.',
			href: '/converse',
			kind: 'conversation'
		},
		{
			title: 'Read or watch',
			copy: 'Import a YouTube video or a text, or have one written at your level.',
			href: '/read',
			kind: 'read'
		},
		{
			title: 'Read a textbook',
			copy: 'Open a textbook PDF and see the words you know marked on the page.',
			href: '/read/pdf',
			kind: 'pages'
		},
		{
			title: 'Write characters',
			copy: 'Write the characters of words you know well, stroke by stroke.',
			href: '/write',
			kind: 'write'
		},
		{
			title: 'Ask the assistant',
			copy: 'Add, look up, edit, or organise words in plain language.',
			href: '/chat',
			kind: 'assistant'
		}
	] as const;

	/** Character writing is Chinese only. */
	let chinese = $state(false);

	$effect(() => {
		if (!browser) return;
		let cancelled = false;
		getProfile()
			.then((profile) => {
				if (!cancelled) chinese = primarySubtag(targetTagOf(profile)) === 'zh';
			})
			.catch(() => undefined);
		return () => {
			cancelled = true;
		};
	});

	const doors = $derived(DOORS.filter((door) => door.kind !== 'write' || chinese));
</script>

<svelte:head>
	<title>Sapling · Explore</title>
</svelte:head>

<main class="shell shell-broad">
	<header class="page-head ll-rise">
		<p class="eyebrow">Find something new</p>
		<h1>Explore</h1>
		<p>
			Meet your language in context. Words you choose here become part of your garden and return
			when it is time to practise.
		</p>
	</header>

	<div class="doors">
		{#each doors as door, index (door.href)}
			<div class="door-wrap ll-rise" style={`animation-delay: ${100 + index * 60}ms`}>
				<a class="card door" href={door.href}>
					<span class="mark" aria-hidden="true">
						{#if door.kind === 'check'}
							<svg viewBox="0 0 24 24"
								><rect x="4" y="4" width="7" height="7" rx="1.6" /><rect
									x="13"
									y="4"
									width="7"
									height="7"
									rx="1.6"
								/><rect x="4" y="13" width="7" height="7" rx="1.6" /><path
									d="m14 16.4 2 2 3.4-3.8"
								/></svg
							>
						{:else if door.kind === 'conversation'}
							<svg viewBox="0 0 24 24"
								><path d="M4.6 6.4h9.6v7.2H8.2l-3.6 3v-3H4.6Z" /><path
									d="M10.6 9.4h8.8v6.2h-2.4v2.6l-3-2.6h-3.4Z"
								/></svg
							>
						{:else if door.kind === 'read'}
							<svg viewBox="0 0 24 24"
								><path d="M12 7.4C9.9 6 7 5.4 3.8 5.6v11.6c3.2-.2 6.1.4 8.2 1.8" /><path
									d="M12 7.4c2.1-1.4 5-2 8.2-1.8v11.6c-3.2-.2-6.1.4-8.2 1.8"
								/><path d="M12 7.4v11.6" /></svg
							>
						{:else if door.kind === 'pages'}
							<svg viewBox="0 0 24 24"
								><path d="M6.4 3.8h8l3.2 3.2v13.2H6.4Z" /><path d="M14.4 3.8V7h3.2" /><path
									d="M9 11h6"
								/><path d="M9 14.4h4" /><path d="M9 17.6h6" /></svg
							>
						{:else if door.kind === 'write'}
							<svg viewBox="0 0 24 24"
								><path d="M4.4 19.6 6 14.8 15.6 5.2a2.3 2.3 0 0 1 3.2 3.2L9.2 18Z" /><path
									d="m13.8 7 3.2 3.2"
								/><path d="M4.4 19.6H20" /></svg
							>
						{:else}
							<svg viewBox="0 0 24 24"
								><path
									d="M20.3 12.2c0 4-3.7 7.2-8.2 7.2a9.4 9.4 0 0 1-2.5-.3L4.6 20.5l1.3-3.7a6.9 6.9 0 0 1-2.2-4.6C3.7 8.2 7.4 5 11.9 5s8.4 3.2 8.4 7.2Z"
								/><path d="M9 11.9h.01M12 11.9h.01M15 11.9h.01" /></svg
							>
						{/if}
					</span>
					<span class="door-copy">
						<strong>{door.title}</strong>
						<span>{door.copy}</span>
					</span>
					<svg class="arrow" viewBox="0 0 24 24" aria-hidden="true"
						><path d="M4.8 12h14" /><path d="m13.4 6.6 5.4 5.4-5.4 5.4" /></svg
					>
				</a>
			</div>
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

	.page-head {
		max-width: 38rem;
	}

	.eyebrow {
		margin: 0 0 0.2rem;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.14em;
		text-transform: uppercase;
	}

	h1 {
		margin: 0;
		font-size: clamp(2.2rem, 8vw, 3.4rem);
		line-height: 1;
	}

	.page-head > p:last-child {
		margin: 0.75rem 0 0;
		color: var(--text-muted);
		font-size: 1.02rem;
		line-height: 1.55;
	}

	.doors {
		display: grid;
		gap: var(--gap);
	}

	.door-wrap {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}

	.door {
		flex: 1;
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		gap: 1rem;
		max-width: none;
		padding: 1.35rem;
		color: var(--text);
		text-decoration: none;
		transition:
			transform 0.16s ease,
			border-color 0.16s ease,
			box-shadow 0.16s ease;
	}

	.door:hover {
		transform: translateY(-2px);
		border-color: var(--border-strong);
		box-shadow: 0 14px 34px rgb(60 50 20 / 14%);
	}

	.door:focus-visible {
		outline: none;
		box-shadow: var(--ring);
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

	.mark svg,
	.arrow {
		width: 1.35rem;
		height: 1.35rem;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.6;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.door-copy {
		display: flex;
		min-width: 0;
		flex-direction: column;
		gap: 0.25rem;
	}

	.door-copy strong {
		font-family: var(--font-display);
		font-size: 1.2rem;
	}

	.door-copy > span {
		color: var(--text-muted);
		line-height: 1.4;
	}

	.arrow {
		color: var(--accent);
	}

	@media (min-width: 48rem) {
		.shell {
			padding-block: 3rem 5rem;
		}

		.doors {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		/* An odd door out takes the whole row rather than leaving a hole. */
		.door-wrap:last-child:nth-child(odd) {
			grid-column: 1 / -1;
		}

		.door {
			grid-template-columns: 1fr auto;
			align-content: start;
			min-height: 14rem;
		}

		.mark {
			grid-column: 1 / -1;
		}

		.door-copy {
			align-self: end;
		}
	}

	/* Five doors on two full rows: three over two, on six tracks. */
	@media (min-width: 72rem) {
		.doors {
			grid-template-columns: repeat(6, minmax(0, 1fr));
		}

		.door-wrap {
			grid-column: span 2;
		}

		/* The second selector outranks the 48rem full-row rule for the fifth. */
		.door-wrap:nth-child(n + 4),
		.door-wrap:last-child:nth-child(odd) {
			grid-column: span 3;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.door {
			transition: none;
		}
	}
</style>
