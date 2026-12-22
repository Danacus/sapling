<div class="spinner" role="status" aria-label="Loading"></div>

<style>
	.spinner {
		--spinner-tone: var(--primary);
		position: relative;
		width: 2.25rem;
		height: 2.25rem;
		margin: 0 auto;
		border: 2px solid var(--border);
		border-top-color: var(--spinner-tone);
		border-radius: 50%;
		animation: spin 0.9s cubic-bezier(0.55, 0.15, 0.4, 0.85) infinite;
	}

	.spinner::after {
		content: '';
		position: absolute;
		inset: 0.3rem;
		border: 2px solid transparent;
		border-bottom-color: color-mix(in srgb, var(--spinner-tone) 45%, transparent);
		border-radius: 50%;
		animation: spin 1.4s linear infinite reverse;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.spinner,
		.spinner::after {
			animation-duration: 2.4s;
			animation-timing-function: linear;
		}
	}
</style>
