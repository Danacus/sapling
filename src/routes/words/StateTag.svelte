<script lang="ts">
	import type { CardState } from '$lib/types';
	import { STATE_LABELS } from '$lib/words/view';

	let { state, label }: { state?: CardState; label?: string } = $props();
</script>

<span class="tag {state}">{label ?? (state && STATE_LABELS[state])}</span>

<style>
	.tag {
		--hue: var(--text-muted);
		padding: 0.02rem 0.4rem;
		border: 1px solid color-mix(in srgb, var(--hue) 42%, transparent);
		border-radius: 999px;
		background: color-mix(in srgb, var(--hue) 11%, transparent);
		/* Toward the ink, so the label keeps its contrast in both themes. */
		color: color-mix(in srgb, var(--hue) 60%, var(--text));
		font-family: var(--font);
		font-size: 0.63rem;
		font-weight: 700;
		letter-spacing: 0.07em;
		text-transform: uppercase;
		white-space: nowrap;
	}

	.new {
		--hue: var(--accent);
	}

	.learning {
		--hue: var(--amber);
	}

	.review {
		--hue: var(--primary);
	}

	.relearning {
		--hue: var(--danger);
	}
</style>
