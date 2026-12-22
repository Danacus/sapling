<!--
	One tappable answer: a full-width `card`, a shrink-to-fit `tile`, or a word `inline` in a
	sentence. The skin is `.tap` in app.css.
-->
<script lang="ts">
	import type { RomanizedToken } from '$lib/romanize';

	import TargetText from './TargetText.svelte';

	let {
		text,
		reading = '',
		tokens = null,
		badge,
		state = 'idle',
		size = 'tile',
		align = 'center',
		fill = false,
		pop = false,
		disabled = false,
		selection = 'none',
		label = '',
		onclick
	}: {
		text: string;
		reading?: string;
		/** Replaces both `text` and `reading`. */
		tokens?: RomanizedToken[] | null;
		badge?: number;
		state?: 'idle' | 'selected' | 'correct' | 'wrong' | 'spent';
		size?: 'card' | 'tile' | 'inline';
		align?: 'start' | 'center';
		fill?: boolean;
		pop?: boolean;
		disabled?: boolean;
		/**
		 * `radio` for one of N in a `radiogroup`, `toggle` for an independent tile, `none` where
		 * picking moves it.
		 */
		selection?: 'radio' | 'toggle' | 'none';
		label?: string;
		onclick: () => void;
	} = $props();

	const picked = $derived(state === 'selected');
</script>

<button
	type="button"
	class="opt tap {size}"
	class:fill
	class:start={align === 'start'}
	class:selected={state === 'selected'}
	class:correct={state === 'correct'}
	class:wrong={state === 'wrong'}
	class:spent={state === 'spent'}
	class:ll-shake={state === 'wrong'}
	class:ll-pop={pop}
	role={selection === 'radio' ? 'radio' : undefined}
	aria-checked={selection === 'radio' ? picked : undefined}
	aria-pressed={selection === 'toggle' ? picked : undefined}
	aria-label={label || undefined}
	{disabled}
	{onclick}
>
	{#if badge !== undefined}
		<span class="key" aria-hidden="true">{badge}</span>
	{/if}
	<span class="label">
		<TargetText {text} {reading} {tokens} />
	</span>
</button>

<style>
	.opt {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 0.85rem;
		min-width: 0;
		line-height: 1.25;
		overflow-wrap: anywhere;
	}

	.opt.start {
		justify-content: flex-start;
		text-align: left;
	}

	.opt.fill {
		width: 100%;
		min-height: 3.4rem;
	}

	.label {
		min-width: 0;
		overflow-wrap: anywhere;
	}

	/* Hanzi close up at a Latin point size. */
	.label > :global(.ruby-text) {
		font-size: 1.15em;
	}

	.opt.card {
		width: 100%;
		padding: 0.85rem 0.9rem;
		font-size: 1rem;
	}

	.opt.tile {
		padding: 0.55rem 0.8rem;
		font-size: 0.95rem;
	}

	.opt.inline {
		padding: 0.4rem 0.55rem;
		border-color: transparent;
		border-bottom: 3px dashed var(--border-strong);
		border-radius: var(--radius-sm);
		background: var(--surface-alt);
		font-family: var(--font-display);
		font-size: 1.1rem;
		font-weight: 700;
		font-variation-settings: 'SOFT' 26;
	}

	.opt.inline:hover:not(:disabled) {
		background: var(--surface);
	}

	.opt.inline:active:not(:disabled) {
		transform: translateY(1px);
		border-bottom-width: 3px;
	}

	.opt.inline :global(.rom) {
		font-family: var(--font);
		font-size: 0.72rem;
		font-weight: 500;
	}

	@media (min-width: 72rem) {
		.opt.inline {
			font-size: 1.45rem;
		}
	}

	/* Before the state rules on purpose: a locked-in `correct` tile and a
	   `spent` chip both want to recede further than a merely disabled one. */
	.opt:disabled {
		cursor: default;
		opacity: 0.75;
	}

	.opt.selected {
		border-color: var(--accent);
		background: var(--accent-soft);
	}

	.opt.inline.selected {
		border-bottom-style: solid;
	}

	.opt.correct {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--primary-strong);
		opacity: 0.6;
		cursor: default;
	}

	/* Apart from `.ll-shake`: reduced motion drops the movement and keeps the colour. */
	.opt.wrong {
		border-color: var(--danger);
		background: color-mix(in srgb, var(--danger) 14%, transparent);
		color: var(--danger);
	}

	.opt.spent {
		border-style: dashed;
		border-bottom-width: 2px;
		opacity: 0.35;
	}

	.key {
		display: grid;
		place-items: center;
		flex: 0 0 auto;
		width: 1.7rem;
		height: 1.7rem;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--surface-alt) 70%, transparent);
		font-size: 0.78rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
		color: var(--text-muted);
		transition:
			border-color 0.12s ease,
			background 0.12s ease,
			color 0.12s ease;
	}

	.opt.selected .key {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 14%, transparent);
		color: var(--accent);
	}

	@media (pointer: coarse) {
		.key {
			display: none;
		}
	}

	@media (min-width: 48rem) {
		.opt.card {
			padding: 1rem 1.1rem;
			font-size: 1.05rem;
		}

		.opt.tile {
			padding: 0.65rem 0.95rem;
			font-size: 1rem;
		}

		.opt.inline {
			padding: 0.45rem 0.7rem;
			font-size: 1.3rem;
		}
	}
</style>
