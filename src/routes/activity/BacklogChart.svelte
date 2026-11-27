<script lang="ts">
	/**
	 * The review backlog as a stepped area, drawn by uPlot on a canvas. Its
	 * colours are read off the page's tokens, so the plot is rebuilt when the
	 * theme flips (`data-theme` on the root).
	 */
	import uPlot from 'uplot';
	import 'uplot/dist/uPlot.min.css';

	let { data, label }: { data: [number[], number[]]; label: string } = $props();

	let host = $state<HTMLDivElement>();
	let theme = $state(0);

	const HEIGHT = 180;

	function token(name: string): string {
		return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
	}

	$effect(() => {
		const observer = new MutationObserver(() => theme++);
		observer.observe(document.documentElement, { attributeFilter: ['data-theme'] });
		return () => observer.disconnect();
	});

	$effect(() => {
		void theme;
		if (!host) return;
		const primary = token('--primary');
		const muted = token('--text-muted');
		const grid = token('--border');
		const font = `600 11px ${token('--font')}`;
		const axis = { stroke: muted, font, grid: { stroke: grid, width: 1 }, ticks: { show: false } };
		const plot = new uPlot(
			{
				width: host.clientWidth,
				height: HEIGHT,
				legend: { show: false },
				cursor: { drag: { x: false, y: false }, points: { size: 7, fill: primary } },
				scales: { y: { range: (_u, _min, max) => [0, Math.max(4, Math.ceil(max * 1.1))] } },
				axes: [
					{ ...axis, grid: { show: false } },
					{ ...axis, size: 36, incrs: [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000] }
				],
				series: [
					{},
					{
						label: 'Due',
						stroke: primary,
						width: 2,
						// A canvas fill takes no `color-mix()`; the tokens are hex, so alpha is two digits.
						fill: /^#[0-9a-f]{6}$/i.test(primary) ? `${primary}38` : primary,
						paths: uPlot.paths.stepped!({ align: 1 }),
						points: { show: false }
					}
				]
			},
			data,
			host
		);
		const resize = new ResizeObserver(() => {
			if (host) plot.setSize({ width: host.clientWidth, height: HEIGHT });
		});
		resize.observe(host);
		return () => {
			resize.disconnect();
			plot.destroy();
		};
	});
</script>

<div class="chart" bind:this={host} role="img" aria-label={label}></div>

<style>
	.chart {
		width: 100%;
		min-height: 180px;
	}
</style>
