<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
	import type { IconName } from '$lib/ui/icons';

	let {
		icon,
		title,
		sub,
		step,
		total
	}: { icon: IconName; title: string; sub: string; step: number; total: number } = $props();
</script>

<nav aria-label="Onboarding progress">
	{#each { length: total } as _, index (index)}
		<span class:done={index + 1 < step} aria-current={index + 1 === step ? 'step' : undefined}
		></span>
	{/each}
</nav>

<header>
	<span class="mark"><Icon name={icon} size="1.5rem" /></span>
	<h1>{title}</h1>
	<p>{sub}</p>
</header>

<style>
	nav {
		display: flex;
		justify-content: center;
		gap: 0.4rem;
		margin-bottom: 1.5rem;
	}

	nav span {
		width: 0.55rem;
		height: 0.3rem;
		border-radius: 2px;
		background: var(--border-strong);
	}

	nav .done {
		background: var(--primary);
	}

	nav [aria-current] {
		width: 1.8rem;
		background: var(--accent);
	}

	header {
		margin-bottom: 1.5rem;
		padding-bottom: 1.35rem;
		border-bottom: 1px dashed var(--border-strong);
		text-align: center;
	}

	.mark {
		display: inline-grid;
		place-items: center;
		width: 3rem;
		height: 3rem;
		margin-bottom: 0.85rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius);
		background: color-mix(in srgb, var(--primary-soft) 65%, transparent);
		color: var(--primary-strong);
	}

	h1 {
		font-size: clamp(1.6rem, 7vw, 1.95rem);
	}

	p {
		margin: 0;
		color: var(--text-muted);
		text-wrap: balance;
	}
</style>
