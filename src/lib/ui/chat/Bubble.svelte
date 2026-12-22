<script lang="ts">
	import type { Snippet } from 'svelte';

	let { mine = false, children }: { mine?: boolean; children: Snippet } = $props();
</script>

<div class="row" class:mine>
	<div class="bubble">{@render children()}</div>
</div>

<style>
	.row {
		display: flex;
		animation: ll-rise 0.28s cubic-bezier(0.2, 0.7, 0.3, 1) both;
	}

	.mine {
		justify-content: flex-end;
	}

	.bubble {
		max-width: min(84%, 38rem);
		padding: 0.7rem 0.9rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		border-bottom-left-radius: 4px;
		background: var(--surface);
		font-size: 0.95rem;
		line-height: 1.5;
		overflow-wrap: break-word;
	}

	.mine .bubble {
		border-color: color-mix(in srgb, var(--accent) 40%, transparent);
		border-bottom-left-radius: var(--radius);
		border-bottom-right-radius: 4px;
		background: color-mix(in srgb, var(--accent) 14%, var(--surface));
	}

	@media (prefers-reduced-motion: reduce) {
		.row {
			animation: none;
		}
	}
</style>
