<script lang="ts">
	import type { Snippet } from 'svelte';

	import Icon from './Icon.svelte';
	import type { IconName } from './icons';

	let {
		title,
		icon,
		danger = false,
		wide = false,
		delay = 60,
		aside,
		children
	}: {
		title: string;
		icon: IconName;
		danger?: boolean;
		/** Lets a card of many small things outgrow the reading measure. */
		wide?: boolean;
		delay?: number;
		aside?: Snippet;
		children: Snippet;
	} = $props();
</script>

<section class="card ll-rise" class:danger class:wide style:animation-delay={`${delay}ms`}>
	<div class="head">
		<span class="mark"><Icon name={icon} /></span>
		<h2>{title}</h2>
		{#if aside}<span class="aside">{@render aside()}</span>{/if}
	</div>
	<hr class="stitch" />
	{@render children()}
</section>

<style>
	.wide {
		max-width: none;
	}

	.head {
		display: flex;
		align-items: center;
		gap: 0.6rem;
	}

	h2 {
		margin: 0;
		font-size: 1.08rem;
	}

	.mark {
		display: grid;
		place-items: center;
		width: 1.85rem;
		height: 1.85rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--primary-soft) 60%, transparent);
		color: var(--primary-strong);
	}

	.stitch {
		margin: 0.85rem 0 1.15rem;
	}

	.aside {
		margin-left: auto;
		color: var(--text-muted);
		font-size: 0.78rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	.danger {
		border-color: color-mix(in srgb, var(--danger) 35%, var(--border));
	}

	.danger .mark {
		border-color: color-mix(in srgb, var(--danger) 40%, var(--border-strong));
		background: color-mix(in srgb, var(--danger) 8%, transparent);
		color: var(--danger);
	}

	/* The last block's own margin would double the card's padding. */
	.card > :global(.field:last-child) {
		margin-bottom: 0;
	}
</style>
