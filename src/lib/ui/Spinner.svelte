<!-- A sprout that opens its leaves, folds them and starts over. Draws in the ink around it. -->
<div class="spinner" role="status" aria-label="Loading">
	<svg viewBox="0 0 36 36" aria-hidden="true">
		<path class="stem" d="M18 34V17" />
		<path class="leaf-shape left" d="M18 21C8 21 3 15 3 6c10 0 15 5 15 15Z" />
		<path class="leaf-shape right" d="M18 17c0-9 5-14 15-14 0 9-5 14-15 14Z" />
	</svg>
</div>

<style>
	.spinner {
		width: 2.5rem;
		height: 2.5rem;
		margin: 0 auto;
		color: var(--spinner-tone, var(--primary));
	}

	svg {
		display: block;
		width: 100%;
		height: 100%;
		overflow: visible;
	}

	.stem {
		fill: none;
		stroke: currentColor;
		stroke-width: 3;
		stroke-linecap: round;
		stroke-dasharray: 17;
		animation: stem 1.9s ease-in-out infinite;
	}

	.leaf-shape {
		fill: currentColor;
		animation: unfold 1.9s ease-in-out infinite;
	}

	.left {
		transform-origin: 18px 21px;
	}

	.right {
		transform-origin: 18px 17px;
		animation-delay: 0.14s;
		opacity: 0.72;
	}

	@keyframes stem {
		0%,
		100% {
			stroke-dashoffset: 17;
		}
		28%,
		80% {
			stroke-dashoffset: 0;
		}
	}

	@keyframes unfold {
		0%,
		20%,
		92%,
		100% {
			transform: scale(0);
		}
		46%,
		74% {
			transform: none;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.stem,
		.leaf-shape {
			animation: none;
		}
	}
</style>
