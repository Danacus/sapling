<script lang="ts" generics="T extends string">
	interface Props {
		label: string;
		options: readonly { value: T; label: string; count?: number }[];
		value: T;
		href: (value: T) => string;
	}

	let { label, options, value, href }: Props = $props();
</script>

<nav aria-label={label}>
	{#each options as option (option.value)}
		<a
			href={href(option.value)}
			aria-current={value === option.value ? 'true' : undefined}
			data-sveltekit-replacestate
			data-sveltekit-noscroll
			data-sveltekit-keepfocus
		>
			{option.label}
			{#if option.count !== undefined}<span>· {option.count}</span>{/if}
		</a>
	{/each}
</nav>

<style>
	nav {
		display: flex;
		gap: 0.25rem;
		padding: 0.25rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface-alt);
	}

	a {
		flex: 1 1 auto;
		padding: 0.45rem 0.75rem;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		color: var(--text-muted);
		font-size: 0.82rem;
		line-height: 1.25;
		text-align: center;
		text-decoration: none;
		white-space: nowrap;
	}

	a:hover {
		color: var(--text);
	}

	a[aria-current] {
		border-color: var(--border);
		background: var(--surface);
		color: var(--text);
	}

	span {
		font-weight: 400;
		font-variant-numeric: tabular-nums;
	}
</style>
