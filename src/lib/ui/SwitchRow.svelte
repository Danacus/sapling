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
		width: 3.1rem;
		height: 1.75rem;
		padding: 0;
		border: 0;
		border-radius: 999px;
		background: var(--border-strong);
		cursor: pointer;
		transition: background 0.15s ease;
	}

	.thumb {
		position: absolute;
		top: 0.2rem;
		left: 0.2rem;
		width: 1.35rem;
		height: 1.35rem;
		border-radius: 50%;
		background: var(--surface);
		transition: transform 0.28s var(--ease-spring);
	}

	[aria-checked='true'] {
		background: var(--primary);
	}

	[aria-checked='true'] .thumb {
		transform: translateX(1.35rem);
	}

	@media (prefers-reduced-motion: reduce) {
		.thumb {
			transition: none;
		}
	}
</style>
