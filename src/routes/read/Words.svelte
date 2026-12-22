<!--
	One line as tappable words. No whitespace between the tokens: it would render as spaces.
-->
<script lang="ts">
	import { offsetOf, type ReadingWord, type WordPosition } from '$lib/reading';

	interface Props {
		words: readonly ReadingWord[];
		line: number;
		open?: WordPosition;
		onpick: (at: WordPosition) => void;
	}

	let { words, line, open, onpick }: Props = $props();

	const placed = $derived(words.map((word, i) => ({ word, offset: offsetOf(words, i) })));
</script>

{#each placed as { word, offset } (offset)}{#if word.key === undefined}{word.text}{:else}<button
			type="button"
			class={['w', `w-${word.status}`, word.maturity && `w-${word.maturity}`]}
			class:is-open={open?.line === line && open.offset === offset}
			data-word="{line}:{offset}"
			onclick={() => onpick({ line, offset })}
			>{#if word.reading}<ruby>{word.text}<rt>{word.reading}</rt></ruby
				>{:else}{word.text}{/if}</button
		>{/if}{/each}

<style>
	/* Inline, so a long word wraps inside the paragraph. */
	.w {
		display: inline;
		margin: 0;
		padding: 0;
		border: 0;
		border-radius: 3px;
		background: none;
		color: inherit;
		font: inherit;
		line-height: inherit;
		text-align: left;
		cursor: pointer;
	}

	.w:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}

	.w.is-open {
		background: var(--w-open, var(--primary-soft));
	}

	ruby {
		ruby-position: over;
		ruby-align: center;
	}

	/* Below 0.72rem pinyin's tone marks stop being distinguishable. */
	rt {
		font-family: var(--font);
		font-size: max(0.5em, 0.72rem);
		font-weight: 500;
		font-variation-settings: normal;
		letter-spacing: 0.02em;
		line-height: 1.2;
		color: var(--rt, var(--text-muted));
		user-select: none;
	}

	.w-tracked {
		text-decoration: underline;
		text-decoration-thickness: 1.5px;
		text-underline-offset: 0.22em;
	}

	.w-new {
		text-decoration-color: var(--u-new);
	}

	.w-young {
		text-decoration-color: var(--u-young);
	}

	.w-solid {
		text-decoration-color: var(--u-solid);
	}
</style>
