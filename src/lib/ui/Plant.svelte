<!--
	One plant, rooted at the middle of its foot. Sized in em, so its owner sets the scale. Every
	crown, petal and blade is the one leaf outline.
-->
<script lang="ts">
	import type { Species } from './meadow';

	let { species, ink = 0 }: { species: Species; ink?: 0 | 1 | 2 } = $props();

	/** A leaf of `length` standing on the origin. */
	const leaf = (length: number, girth = 0.42) => {
		const wide = length * girth;
		return `M0 0C${-wide} ${-0.12 * length} ${-wide} ${-0.62 * length} 0 ${-length}C${wide} ${-0.62 * length} ${wide} ${-0.12 * length} 0 0Z`;
	};

	const PETALS = [0, 45, 90, 135, 180, 225, 270, 315];
	const RAYS = [0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330];
</script>

{#snippet pair(y: number, length: number, turn: number)}
	<path class="green" d={leaf(length)} transform="translate(0 {y}) rotate({-turn})" />
	<path class="green light" d={leaf(length)} transform="translate(0 {y}) rotate({turn})" />
{/snippet}

<svg viewBox="-50 -120 100 120" class="ink-{ink}" aria-hidden="true">
	{#if species === 'sprout'}
		<path class="stem" d="M0 0V-20" />
		{@render pair(-18, 25, 52)}
	{:else if species === 'shoot'}
		<path class="stem" d="M0 0V-52" />
		{@render pair(-14, 24, 66)}
		{@render pair(-32, 21, 58)}
		<path class="green light" d={leaf(24)} transform="translate(0 -48)" />
	{:else if species === 'tulip'}
		<path class="stem" d="M0 0V-46" />
		{@render pair(0, 34, 26)}
		<path class="bloom" d={leaf(28, 0.5)} transform="translate(0 -42) rotate(-24)" />
		<path class="bloom" d={leaf(28, 0.5)} transform="translate(0 -42) rotate(24)" />
		<path class="bloom deep" d={leaf(27, 0.44)} transform="translate(0 -41)" />
	{:else if species === 'daisy'}
		<path class="stem" d="M0 0V-44" />
		{@render pair(-8, 22, 58)}
		<g transform="translate(0 -52)">
			{#each PETALS as turn (turn)}
				<path class="petal" d={leaf(18, 0.4)} transform="rotate({turn})" />
			{/each}
			<circle class="pollen" r="6" />
		</g>
	{:else if species === 'sunflower'}
		<path class="stem" d="M0 0V-62" />
		{@render pair(-10, 26, 62)}
		{@render pair(-28, 20, 66)}
		<g transform="translate(0 -72)">
			{#each RAYS as turn (turn)}
				<path class="ray" d={leaf(22, 0.34)} transform="rotate({turn})" />
			{/each}
			<circle class="seeds" r="9.5" />
		</g>
	{:else if species === 'poppy'}
		<path class="stem" d="M0 0C0 -20 6 -30 1 -50" />
		{@render pair(-4, 26, 40)}
		<g transform="translate(1 -52)">
			<path class="bloom deep" d={leaf(27, 0.75)} transform="rotate(-48)" />
			<path class="bloom deep" d={leaf(27, 0.75)} transform="rotate(48)" />
			<path class="bloom" d={leaf(27, 0.8)} />
			<circle class="seeds" cy="-7" r="4.5" />
		</g>
	{:else if species === 'bell'}
		<path class="stem" d="M0 0V-70" />
		{@render pair(0, 34, 20)}
		{#each [[-26, -118], [-38, 122], [-50, -126], [-61, 132]] as [y, turn] (y)}
			<path class="bloom" d={leaf(19, 0.55)} transform="translate(0 {y}) rotate({turn})" />
		{/each}
		<path class="bloom deep" d={leaf(14, 0.5)} transform="translate(0 -68)" />
	{:else if species === 'leaf'}
		<path class="crown" d={leaf(98, 0.44)} transform="translate(0 -18)" />
		<path class="trunk" d="M0 0V-84M0 -40L-15 -56M0 -54L15 -70" />
	{:else if species === 'bush'}
		<path class="crown" d="M-36 0a19 19 0 0 1 6-34 25 25 0 0 1 46-6 21 21 0 0 1 21 40Z" />
		{#each [[-18, -18], [2, -34], [20, -16], [-2, -12]] as [cx, cy] (cx)}
			<circle class="berry" {cx} {cy} r="3.6" />
		{/each}
	{:else}
		<path class="trunk" d="M0 0V-52M0 -30L-14 -48M0 -36L14 -52" />
		<path
			class={species === 'blossom' ? 'bloom' : 'crown'}
			d="M-22 -38a22 22 0 0 1-8-40 26 26 0 0 1 48-20 24 24 0 0 1 14 46 20 20 0 0 1-30 12 22 22 0 0 1-24 2Z"
		/>
		{#if species === 'blossom'}
			{#each [[-18, -64], [4, -86], [20, -62], [-2, -54]] as [cx, cy] (cx)}
				<circle class="petal" {cx} {cy} r="3.4" />
			{/each}
		{/if}
	{/if}
</svg>

<style>
	svg {
		--green: var(--plant-1, #1f7d49);
		--light: var(--plant-2, #57b064);
		--flower: var(--plant-bloom, #ee6f98);
		--flower-deep: var(--plant-bloom-deep, #cf3f72);
		--wood: var(--plant-wood, #6d4c3a);
		--sun: var(--warn);
		display: block;
		width: 5em;
		height: 6em;
		overflow: visible;
	}

	.ink-1 {
		--green: var(--plant-2, #57b064);
		--light: var(--plant-3, #9bcf62);
		--flower: var(--sun);
		--flower-deep: var(--amber);
	}

	.ink-2 {
		--green: var(--plant-4, #2f9466);
	}

	.stem,
	.trunk {
		fill: none;
		stroke: var(--green);
		stroke-width: 4;
		stroke-linecap: round;
	}

	.trunk {
		stroke: var(--wood);
	}

	.green,
	.crown {
		fill: var(--green);
	}

	.green.light {
		fill: var(--light);
	}

	.bloom {
		fill: var(--flower);
	}

	.bloom.deep {
		fill: var(--flower-deep);
	}

	/* A flowering tree is always in blossom, whatever its ink. */
	.trunk + .bloom {
		fill: var(--plant-bloom, #ee6f98);
	}

	.petal {
		fill: var(--plant-petal, #fff7f2);
	}

	.ray {
		fill: var(--sun);
	}

	.seeds {
		fill: var(--plant-seed, #51352a);
	}

	.pollen,
	.berry {
		fill: var(--sun);
	}
</style>
