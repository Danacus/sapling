<!--
	The learner's words as a plot of land: a sprout per new word, a shoot per growing one, trees
	and flowers for the rooted. Day in the light theme, night in the dark. Fills its parent, which
	must be positioned. From 48rem `clear` keeps the trees off that share of its left side.
-->
<script lang="ts">
	import type { Garden } from '$lib/types';

	import { groundAt, hillPath, plantsOf, type Row } from './meadow';
	import Plant from './Plant.svelte';

	let { garden, clear = 0 }: { garden: Pick<Garden, 'new' | 'young' | 'solid'>; clear?: number } =
		$props();

	const ROWS: Row[] = [0, 1, 2];
	const plants = $derived(plantsOf(garden));

	/** Where a plant stands: `left` and `bottom`, on its own row's ground. */
	const at = (row: Row, x: number) =>
		`${(3 + x * 94).toFixed(1)}% ${(groundAt(row, 0.03 + x * 0.94) * 100 - 1).toFixed(1)}%`.split(
			' '
		);

	const LIGHTS = [
		[12, 30, 0],
		[31, 46, 2.1],
		[52, 24, 4.4],
		[68, 41, 1.2],
		[83, 28, 3.3],
		[93, 49, 5.2]
	];
</script>

<div class="meadow" aria-hidden="true">
	<div class="orb"></div>
	<div class="cloud"></div>
	<div class="cloud far"></div>
	<div class="land">
		{#each ROWS as row (row)}
			<svg class="hill hill-{row}" viewBox="0 0 100 100" preserveAspectRatio="none">
				<path d={hillPath(row)} />
			</svg>
			{#each plants.filter((plant) => plant.row === row) as { id, species, x, size, tall, flip, ink }, index (id)}
				{@const [left, bottom] = at(row, x)}
				{@const [clearLeft, clearBottom] = at(row, tall ? clear + x * (1 - clear) : x)}
				<div
					class="plant row-{row}"
					style:--left={left}
					style:--bottom={bottom}
					style:--clear-left={clearLeft}
					style:--clear-bottom={clearBottom}
					style:--size={size}
					style:--late={`${120 + row * 110 + index * 45}ms`}
				>
					<div class="rooted" class:flip><Plant {species} {ink} /></div>
				</div>
			{/each}
		{/each}
		{#each LIGHTS as [left, bottom, delay] (left)}
			<i
				class="firefly"
				style:left={`${left}%`}
				style:bottom={`${bottom}%`}
				style:animation-delay={`${-delay}s`}
			></i>
		{/each}
	</div>
</div>

<style>
	.meadow {
		--air: #cdeaf3;
		--hill-0: #b5dfaa;
		--hill-1: #7fc784;
		--hill-2: #46a566;
		--plant-1: #1b7444;
		--plant-2: #3f9f52;
		--plant-3: #a6d65f;
		--plant-4: #258a68;
		position: absolute;
		inset: 0;
		z-index: -1;
		overflow: hidden;
		border-radius: inherit;
		background: var(--air);
		container-type: inline-size;
	}

	:global(html[data-theme='dark']) .meadow {
		--air: #11303f;
		--hill-0: #1c4f4a;
		--hill-1: #18423f;
		--hill-2: #113331;
		--plant-1: #2f8a5c;
		--plant-2: #4bab70;
		--plant-3: #8fd07c;
		--plant-4: #2b7d74;
		--plant-bloom: #d9739b;
		--plant-bloom-deep: #b64c7c;
		--plant-petal: #f4e6ee;
		--plant-wood: #8a6a58;
	}

	/* The sun, or a crescent cut by the night around it. */
	.orb {
		position: absolute;
		top: var(--orb, 9%);
		right: 9%;
		width: 4.6rem;
		height: 4.6rem;
		border-radius: 50%;
		background: var(--warn);
		animation: orb 1.1s var(--ease-out) backwards;
	}

	:global(html[data-theme='dark']) .orb {
		background: none;
		box-shadow: inset -1.1rem -0.5rem 0 0 #f7edc4;
		transform: rotate(-12deg);
	}

	@keyframes orb {
		from {
			transform: translateY(9rem);
		}
	}

	.cloud {
		position: absolute;
		top: calc(var(--orb, 9%) + 3%);
		right: 27%;
		width: 5.4rem;
		height: 1.35rem;
		border-radius: 999px;
		background: #f7fcfb;
		animation: drift 90s ease-in-out infinite alternate;
	}

	.cloud::before {
		content: '';
		position: absolute;
		bottom: 0;
		left: 1.2rem;
		width: 2.5rem;
		height: 2.5rem;
		border-radius: 50%;
		background: inherit;
	}

	.cloud.far {
		top: calc(var(--orb, 9%) + 20%);
		right: 2%;
		scale: 0.68;
		animation-duration: 130s;
	}

	/* At night the same two drift by as stars. */
	:global(html[data-theme='dark']) .cloud {
		width: 3px;
		height: 3px;
		background: #f7edc4;
		box-shadow:
			-7rem 1.6rem 0 #f7edc4,
			-13rem -0.6rem 0 -0.5px #f7edc4,
			-21rem 2.4rem 0 #f7edc4,
			5rem 4.4rem 0 -0.5px #f7edc4,
			11rem 3.1rem 0 #f7edc4;
	}

	:global(html[data-theme='dark']) .cloud::before {
		display: none;
	}

	@keyframes drift {
		to {
			transform: translateX(-5rem);
		}
	}

	.land {
		position: absolute;
		inset: auto 0 0;
		height: var(--land, 58%);
	}

	.hill {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
	}

	.hill-0 {
		fill: var(--hill-0);
	}

	.hill-1 {
		fill: var(--hill-1);
	}

	.hill-2 {
		fill: var(--hill-2);
	}

	.plant {
		position: absolute;
		bottom: var(--bottom);
		left: var(--left);
		font-size: calc(var(--size) * clamp(0.6rem, 0.42rem + 0.72cqw, 0.92rem));
		transform: translateX(-50%);
	}

	@media (min-width: 48rem) {
		.plant {
			bottom: var(--clear-bottom);
			left: var(--clear-left);
		}
	}

	.row-0 {
		scale: 0.72;
		transform-origin: bottom;
	}

	.rooted {
		transform-origin: 50% 100%;
		animation: grow 0.75s var(--ease-spring) var(--late) backwards;
	}

	.flip :global(svg) {
		scale: -1 1;
	}

	@keyframes grow {
		from {
			transform: scale(0);
		}
	}

	/* Brushed by a pointer, it bends. */
	.plant :global(svg) {
		transform-origin: 50% 100%;
	}

	.plant:hover :global(svg) {
		animation: rustle 0.9s ease-out;
	}

	@keyframes rustle {
		20% {
			transform: rotate(7deg);
		}
		45% {
			transform: rotate(-5deg);
		}
		70% {
			transform: rotate(2.5deg);
		}
	}

	.firefly {
		display: none;
	}

	:global(html[data-theme='dark']) .firefly {
		display: block;
		position: absolute;
		width: 0.3rem;
		height: 0.3rem;
		border-radius: 50%;
		background: var(--warn);
		box-shadow: 0 0 0.6rem 0.12rem color-mix(in srgb, var(--warn) 55%, transparent);
		animation: firefly 7s ease-in-out infinite;
	}

	@keyframes firefly {
		0%,
		100% {
			opacity: 0;
			transform: none;
		}
		30%,
		60% {
			opacity: 0.9;
		}
		50% {
			transform: translate(1.4rem, -1.1rem);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.orb,
		.cloud,
		.rooted,
		.plant:hover :global(svg) {
			animation: none;
		}

		:global(html[data-theme='dark']) .firefly {
			animation: none;
			opacity: 0.8;
		}
	}
</style>
