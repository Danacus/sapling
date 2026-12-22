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
	<span class="mark leaf"><Icon name={icon} size="1.5rem" /></span>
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
		border-radius: 999px;
		transition: width 0.4s var(--ease-spring);
		background: var(--border-strong);
	}

	nav .done {
		background: var(--primary);
	}

	nav [aria-current] {
		width: 1.8rem;
		background: var(--primary);
	}

	header {
		margin-bottom: 1.5rem;

		text-align: center;
	}

	.mark {
		width: 3.75rem;
		height: 3.75rem;
		margin: 0 auto 0.85rem;
	}

	h1 {
		font-size: clamp(1.9rem, 8vw, 2.4rem);
	}

	p {
		margin: 0;
		color: var(--text-muted);
		text-wrap: balance;
	}
</style>
