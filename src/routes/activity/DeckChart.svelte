<!--
  Stepped areas over days, drawn by uPlot. Charts sharing a `sync` key move one
  cursor together, and later lines draw over earlier ones.
-->
<script lang="ts" module>
	/** `token` is the CSS variable of its colour, `fill` the opacity under it. */
	export type DeckLine = { label: string; values: number[]; token: string; fill: number };
</script>

<script lang="ts">
	import uPlot from 'uplot';
	import 'uplot/dist/uPlot.min.css';

	let {
		xs,
		lines,
		label,
		height = 160,
		xAxis = true,
		sync,
		onhover
	}: {
		xs: number[];
		lines: DeckLine[];
		label: string;
		height?: number;
		xAxis?: boolean;
		sync?: string;
		/** The hovered x index, or null when the cursor leaves. */
		onhover?: (index: number | null) => void;
	} = $props();

	let host = $state<HTMLDivElement>();
	/** Bumped when the theme flips: the canvas has the old colours baked in. */
	let theme = $state(0);

	function token(name: string): string {
		return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
	}

	/** A canvas fill takes no `color-mix()`, but the tokens are hex. */
	function translucent(hex: string, alpha: number): string {
		if (!/^#[0-9a-f]{6}$/i.test(hex)) return hex;
		const byte = Math.round(Math.min(1, Math.max(0, alpha)) * 255);
		return `${hex}${byte.toString(16).padStart(2, '0')}`;
	}

	$effect(() => {
		const observer = new MutationObserver(() => theme++);
		observer.observe(document.documentElement, { attributeFilter: ['data-theme'] });
		return () => observer.disconnect();
	});

	$effect(() => {
		void theme;
		if (!host) return;
		const muted = token('--text-muted');
		const grid = token('--border');
		const font = `600 11px ${token('--font')}`;
		const axis = { stroke: muted, font, grid: { stroke: grid, width: 1 }, ticks: { show: false } };
		const first = token(lines[0]?.token ?? '--primary');
		const plot = new uPlot(
			{
				width: host.clientWidth,
				height,
				// A fixed right edge, or the x-axis's last label would widen one chart alone.
				padding: [8, 20, null, null],
				legend: { show: false },
				cursor: {
					drag: { x: false, y: false },
					y: false,
					points: { size: 8, fill: (u, i) => token(lines[i - 1]?.token ?? '--primary') },
					...(sync ? { sync: { key: sync } } : {})
				},
				scales: { y: { range: (_u, _min, max) => [0, Math.max(4, Math.ceil(max * 1.1))] } },
				axes: [
					{ ...axis, grid: { show: false }, show: xAxis },
					{
						...axis,
						size: 44,
						incrs: [1, 2, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000, 25000, 50000]
					}
				],
				series: [
					{},
					...lines.map((line) => {
						const colour = token(line.token) || first;
						return {
							label: line.label,
							stroke: colour,
							width: 2,
							fill: translucent(colour, line.fill),
							paths: uPlot.paths.stepped!({ align: 1 }),
							points: { show: false }
						};
					})
				],
				hooks: onhover ? { setCursor: [(u: uPlot) => onhover(u.cursor.idx ?? null)] } : {}
			},
			[xs, ...lines.map((line) => line.values)],
			host
		);
		const resize = new ResizeObserver(() => {
			if (host) plot.setSize({ width: host.clientWidth, height });
		});
		resize.observe(host);
		return () => {
			resize.disconnect();
			plot.destroy();
		};
	});
</script>

<div
	class="chart"
	bind:this={host}
	role="img"
	aria-label={label}
	style:min-height="{height}px"
></div>

<style>
	.chart {
		width: 100%;
	}
</style>
