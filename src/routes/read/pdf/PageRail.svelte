<script lang="ts">
	import type { PdfView } from './pdf-view.svelte';

	let { view }: { view: PdfView } = $props();

	let rail = $state<HTMLElement | null>(null);
	const thumbs = $state<Record<number, string>>({});
	let closed = false;

	$effect(() => () => {
		closed = true;
		for (const url of Object.values(thumbs)) URL.revokeObjectURL(url);
	});

	async function draw(page: number) {
		try {
			const url = await view.doc.thumbnail(page);
			if (closed) URL.revokeObjectURL(url);
			else thumbs[page] = url;
		} catch {}
	}

	/** Draws a thumbnail once its slot nears the rail's view, not a whole book at once. */
	const lazily = (page: number) => (slot: HTMLElement) => {
		const observer = new IntersectionObserver(
			(entries) => {
				if (!entries.some((entry) => entry.isIntersecting)) return;
				observer.disconnect();
				void draw(page);
			},
			{ root: slot.parentElement, rootMargin: '300px 0px' }
		);
		observer.observe(slot);
		return () => observer.disconnect();
	};

	// Scrolled by hand: `scrollIntoView` would also scroll the window.
	$effect(() => {
		const slot = rail?.querySelector<HTMLElement>(`[data-page="${view.page}"]`);
		if (!rail || !slot) return;
		const top = slot.offsetTop;
		if (top >= rail.scrollTop && top + slot.offsetHeight <= rail.scrollTop + rail.clientHeight) {
			return;
		}
		const target = top - (rail.clientHeight - slot.offsetHeight) / 2;
		// Gliding past eighty slots would draw all eighty.
		const far = Math.abs(target - rail.scrollTop) > rail.clientHeight * 2;
		rail.scrollTo({ top: target, behavior: far ? 'instant' : 'smooth' });
	});
</script>

<aside aria-label="Pages" bind:this={rail}>
	{#each { length: view.doc.count }, i (i)}
		{@const page = i + 1}
		<button
			type="button"
			aria-current={page === view.page ? 'page' : undefined}
			aria-label={`Page ${page}`}
			data-page={page}
			onclick={() => view.goTo(page)}
			{@attach lazily(page)}
		>
			<span
				>{#if thumbs[page]}<img src={thumbs[page]} alt="" />{/if}</span
			>
			{page}
		</button>
	{/each}
</aside>

<style>
	/* Positioned, so a slot's `offsetTop` is measured from the rail. */
	aside {
		position: relative;
		display: grid;
		justify-items: center;
		align-content: start;
		gap: 0.85rem;
		min-height: 0;
		padding: 0.25rem 0.4rem 0.6rem;
		overflow-y: auto;
		overscroll-behavior: contain;
		scrollbar-width: thin;
		scrollbar-color: var(--border) transparent;
	}

	button {
		display: grid;
		justify-items: center;
		gap: 0.25rem;
		padding: 0;
		border: 0;
		background: none;
		color: var(--text-muted);
		font: inherit;
		font-size: 0.82rem;
		cursor: pointer;
	}

	span {
		width: 5.25rem;
		aspect-ratio: 1 / 1.41;
		overflow: hidden;
		border: 1px solid var(--border);
		border-radius: 3px;
		background: #fff;
	}

	img {
		display: block;
		width: 100%;
		height: 100%;
		object-fit: contain;
	}

	button:hover span {
		border-color: var(--border-strong);
	}

	[aria-current='page'] {
		color: var(--text);
		font-weight: 700;
	}

	[aria-current='page'] span {
		border: 2px solid var(--primary);
		box-shadow: 0 0 0 4px var(--primary-soft);
	}

	button:focus-visible {
		outline: none;
	}

	button:focus-visible span {
		box-shadow: var(--ring);
	}
</style>
