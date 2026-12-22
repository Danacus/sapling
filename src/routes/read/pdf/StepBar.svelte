<script lang="ts">
	let { label, done = 0, total = 0 }: { label: string; done?: number; total?: number } = $props();
</script>

<div
	class="bar"
	class:indeterminate={!total}
	role="progressbar"
	aria-label={label}
	aria-valuemin="0"
	aria-valuemax={total || undefined}
	aria-valuenow={total ? done : undefined}
>
	<div style:width={total ? `${(done / total) * 100}%` : undefined}></div>
</div>

<style>
	.bar {
		height: 0.4rem;
		overflow: hidden;
		border-radius: 999px;
		background: var(--surface-alt);
	}

	.bar > div {
		height: 100%;
		border-radius: inherit;
		background: var(--primary);
		transition: width 0.2s ease;
	}

	.indeterminate > div {
		width: 35%;
		animation: slide 1.2s ease-in-out infinite;
	}

	@keyframes slide {
		from {
			transform: translateX(-100%);
		}
		to {
			transform: translateX(300%);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.indeterminate > div {
			animation: none;
			width: 100%;
			opacity: 0.4;
		}
	}
</style>
