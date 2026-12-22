<script lang="ts">
	let {
		label,
		hint,
		checked,
		onchange
	}: {
		label: string;
		hint: string;
		checked: boolean;
		onchange: (checked: boolean) => void;
	} = $props();
</script>

<div class="row field">
	<div class="copy">
		<span class="caps">{label}</span>
		<p class="hint">{hint}</p>
	</div>
	<button
		type="button"
		role="switch"
		aria-checked={checked}
		aria-label={label}
		onclick={() => onchange(!checked)}
	>
		<span class="thumb"></span>
	</button>
</div>

<style>
	.row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
	}

	.copy {
		min-width: 0;
	}

	.hint {
		margin-top: 0.2rem;
	}

	button {
		position: relative;
		flex: 0 0 auto;
		width: 3rem;
		height: 1.75rem;
		padding: 0;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-sm);
		background: var(--surface-alt);
		box-shadow: inset 0 1px 2px rgb(60 50 20 / 8%);
		cursor: pointer;
		transition:
			background 0.15s ease,
			border-color 0.15s ease;
	}

	.thumb {
		position: absolute;
		top: 0.15rem;
		left: 0.15rem;
		width: 1.3rem;
		height: 1.3rem;
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		background: var(--surface);
		transition: transform 0.16s cubic-bezier(0.2, 0.7, 0.3, 1);
	}

	[aria-checked='true'] {
		border-color: var(--primary-strong);
		background: var(--primary);
	}

	[aria-checked='true'] .thumb {
		border-color: var(--primary-strong);
		transform: translateX(1.28rem);
	}

	@media (prefers-reduced-motion: reduce) {
		.thumb {
			transition: none;
		}
	}
</style>
