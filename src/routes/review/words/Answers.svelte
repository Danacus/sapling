<script lang="ts">
	import InlineStatus from '$lib/ui/InlineStatus.svelte';

	import { formatInterval, GRADES } from '../review';
	import type { Sitting } from './sitting.svelte';

	let { sitting, now }: { sitting: Sitting; now: number } = $props();
</script>

<div class="actions">
	<InlineStatus status={sitting.saving.status} message={sitting.saving.message} />
	{#if sitting.current && !sitting.revealed}
		<button type="button" class="btn btn-primary btn-block" onclick={sitting.reveal}>
			Show answer <small>Space</small>
		</button>
	{:else if sitting.current}
		<div class="grades" role="group" aria-label="How well did you know it?">
			{#each GRADES as { grade, label }, index (grade)}
				<button
					type="button"
					class="btn {label.toLowerCase()}"
					class:btn-primary={label === 'Good'}
					disabled={sitting.saving.busy}
					onclick={() => sitting.grade(grade)}
				>
					{label}
					<small>{formatInterval(sitting.current.intervals[index] ?? now, now)}</small>
				</button>
			{/each}
		</div>
	{/if}
</div>

<style>
	/* Sticky, so a tall back scrolls under the buttons instead of pushing them off. */
	.actions {
		position: sticky;
		bottom: calc(4.6rem + env(safe-area-inset-bottom));
		z-index: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.5rem;
		margin-top: auto;
		padding-block: 0.5rem 0.75rem;
	}

	/* One height for both rows, so turning the card over moves nothing. */
	.btn {
		min-height: 3.75rem;
	}

	small {
		font-weight: 500;
		opacity: 0.85;
	}

	.grades {
		display: grid;
		grid-template-columns: 1fr 0.8fr 1fr 0.8fr;
		gap: 0.5rem;
		width: 100%;
	}

	.grades .btn {
		flex-direction: column;
		gap: 0.15rem;
		padding: 0.5rem 0.25rem;
	}

	/* From forgotten to effortless, by hue. */
	.again,
	.hard,
	.easy {
		background: var(--tint);
		color: color-mix(in srgb, var(--hue) 65%, var(--text));
		box-shadow: 0 4px 0 color-mix(in srgb, var(--hue) 45%, var(--tint));
	}

	.again:active:not(:disabled),
	.hard:active:not(:disabled),
	.easy:active:not(:disabled) {
		box-shadow: 0 1px 0 color-mix(in srgb, var(--hue) 45%, var(--tint));
	}

	.again {
		--hue: var(--danger);
		--tint: var(--danger-soft);
	}

	.hard {
		--hue: var(--amber);
		--tint: var(--warn-soft);
	}

	.easy {
		--hue: var(--sky);
		--tint: var(--sky-soft);
	}

	@media (min-width: 48rem) {
		.actions {
			bottom: 0;
			padding-block-end: 1.5rem;
		}
	}

	@media (min-width: 72rem) {
		.actions {
			position: static;
			margin-top: 0;
			padding-block: 0;
		}
	}
</style>
