<script lang="ts">
	let {
		value,
		color = 'var(--primary)',
		label
	}: { value: number; color?: string; label?: string } = $props();

	const pct = $derived(Math.round(Math.max(0, Math.min(1, value)) * 100));
</script>

<div
	class="bar"
	role="progressbar"
	aria-valuenow={pct}
	aria-valuemin={0}
	aria-valuemax={100}
	aria-label={label}
>
	<div class="fill" style={`width: ${pct}%; background: ${color};`}></div>
</div>

<style>
	.bar {
		width: 100%;
		height: 0.55rem;
		border-radius: 999px;
		background: var(--surface-alt);
		overflow: hidden;
	}

	.fill {
		position: relative;
		height: 100%;
		border-radius: inherit;
		transition:
			width 0.6s var(--ease-out),
			background 0.3s ease;
	}

	@media (prefers-reduced-motion: reduce) {
		.fill {
			transition: none;
		}
	}
</style>
