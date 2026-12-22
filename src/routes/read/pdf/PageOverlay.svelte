<!--
  The learner's words over one printed page: a transparent button on each word's
  glyphs, in percentages of the page, so a zoom moves nothing.
-->
<script lang="ts">
	import type { WordPosition } from '$lib/reading';

	import type { OverlayData } from './overlays.svelte';
	import type { PageBox } from './printed-page';

	interface Props {
		data: OverlayData;
		open?: WordPosition;
		onpick: (at: WordPosition) => void;
	}

	let { data, open, onpick }: Props = $props();

	const at = ({ left, top, width, height }: PageBox) =>
		`left:${left}%;top:${top}%;width:${width}%;height:${height}%`;
</script>

{#each data.unsure as box, i (i)}<span class="unsure" style={at(box)}></span>{/each}
{#each data.debug as box, i (i)}<span class="debug" style={at(box)}></span>{/each}
{#each data.marks as mark (`${mark.line}:${mark.offset}`)}
	<button
		type="button"
		class={[`w-${mark.word.status}`, mark.word.maturity && `w-${mark.word.maturity}`]}
		class:is-open={open?.line === mark.line && open.offset === mark.offset}
		style={at(mark)}
		aria-label={mark.word.text}
		data-word="{mark.line}:{mark.offset}"
		onclick={() => onpick({ line: mark.line, offset: mark.offset })}
	></button>
{/each}

<style>
	span,
	button {
		position: absolute;
		border-radius: 2px;
	}

	.debug {
		border: 1px solid rgb(0 120 255 / 50%);
	}

	.unsure {
		outline: 1.5px dashed var(--accent);
		outline-offset: 2px;
	}

	button {
		padding: 0;
		border: 0;
		background: transparent;
		cursor: pointer;
		pointer-events: auto;
	}

	button:hover,
	.is-open {
		background: color-mix(in srgb, var(--primary) 18%, transparent);
	}

	button:focus-visible {
		outline: 2px solid var(--primary);
		outline-offset: 1px;
	}

	.w-tracked {
		border-bottom: 3px solid var(--u-solid);
	}

	.w-young {
		border-bottom-color: var(--u-young);
	}

	.w-new {
		border-bottom-color: var(--u-new);
	}
</style>
