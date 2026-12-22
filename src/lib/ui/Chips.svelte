<script lang="ts" generics="T extends string">
	let {
		label,
		options,
		value,
		disabled = false,
		onchange
	}: {
		label: string;
		options: readonly { value: T; label: string }[];
		value: T | undefined;
		disabled?: boolean;
		onchange: (value: T) => void;
	} = $props();
</script>

<div class="chips" role="group" aria-label={label}>
	{#each options as option (option.value)}
		<button
			type="button"
			aria-pressed={value === option.value}
			{disabled}
			onclick={() => onchange(option.value)}
		>
			{option.label}
		</button>
	{/each}
</div>

<style>
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}

	button {
		padding: 0.35rem 0.8rem;
		border: 1px solid var(--border-strong);
		border-radius: 999px;
		background: var(--surface);
		color: var(--text-muted);
		font: inherit;
		font-size: 0.83rem;
		font-weight: 500;
		cursor: pointer;
		transition:
			border-color 0.15s ease,
			background 0.15s ease,
			color 0.15s ease;
	}

	button:hover:not(:disabled) {
		border-color: var(--text-muted);
		background: var(--surface-alt);
		color: var(--text);
	}

	button[aria-pressed='true'] {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--text);
		font-weight: 700;
	}

	button:disabled {
		cursor: default;
	}
</style>
