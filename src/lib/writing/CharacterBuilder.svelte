<!--
	One character to put together from its parts. The core picks the tiles; a right one goes to its
	own place and is drawn there. Offline, the parts are set in type instead.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import type { CharacterBuild } from '$lib/types';

	import { layoutBoxes, strokeBoxes } from './boxes';
	import { strokesOf, type Strokes } from './strokes';

	let {
		character,
		build,
		tag,
		onresult,
		children
	}: {
		character: string;
		build: CharacterBuild;
		tag: string | undefined;
		onresult: (outcome: { mistakes: number; hinted: boolean }) => void;
		/** Takes the tiles' place once the character stands. */
		children: Snippet;
	} = $props();

	const uid = $props.id();
	// svelte-ignore state_referenced_locally
	let placed = $state(build.parts.map((part) => part.given));
	let wrong = $state<string[]>([]);
	let finished = $state(false);
	let strokes = $state.raw<Strokes | null>(null);

	const missing = $derived(placed.filter((done) => !done).length);
	const asked = $derived(build.parts.filter((part) => !part.given).length);
	const boxes = $derived(
		strokes ? strokeBoxes(strokes.medians, build.strokes) : layoutBoxes(build.layout)
	);

	$effect(() => {
		let live = true;
		void strokesOf(character).then((loaded) => {
			if (live && loaded?.outlines.length === build.strokes.length) strokes = loaded;
		});
		return () => {
			live = false;
		};
	});

	function finish(hinted: boolean) {
		if (finished) return;
		finished = true;
		onresult({ mistakes: wrong.length, hinted });
	}

	const slotFor = (part: string) =>
		build.parts.findIndex((wanted, i) => !placed[i] && wanted.part === part);

	function pick(part: string) {
		const slot = slotFor(part);
		if (slot < 0) {
			wrong.push(part);
			return;
		}
		placed[slot] = true;
		if (missing === 0) finish(false);
	}

	function reveal() {
		placed = placed.map(() => true);
		finish(true);
	}

	/** Used up: it was right, and nothing more needs it. */
	const spent = (part: string) =>
		slotFor(part) < 0 && build.parts.some((wanted) => wanted.part === part && !wanted.given);

	/** A stroke's turn among its own part's. */
	const turn = (stroke: number) =>
		build.strokes.slice(0, stroke).filter((part) => part === build.strokes[stroke]).length;

	const line = (median: [number, number][]) =>
		`M${median.map((point) => point.join(' ')).join('L')}`;
</script>

<div class="builder">
	<div class="pad" lang={tag}>
		<svg
			viewBox="0 0 1024 1024"
			role="img"
			aria-label={finished ? character : `The character, ${missing} of its parts missing`}
		>
			{#if build.showLayout}
				{#each boxes as box, i (i)}
					{#if !placed[i]}
						<rect class="slot" {...box} rx="36" />
					{/if}
				{/each}
			{/if}
			{#if strokes}
				<g transform="translate(0 900) scale(1 -1)">
					{#each strokes.outlines as outline, i (i)}
						{#if placed[build.strokes[i]]}
							<g
								class="stroke"
								class:given={build.parts[build.strokes[i]].given}
								style:--turn={turn(i)}
							>
								<clipPath id="{uid}-{i}"><path d={outline} /></clipPath>
								<path
									class="ink"
									d={line(strokes.medians[i])}
									pathLength="1"
									clip-path="url(#{uid}-{i})"
								/>
								<path class="outline" d={outline} />
							</g>
						{/if}
					{/each}
				</g>
			{:else if finished}
				<text class="whole" x="512" y="512">{character}</text>
			{:else}
				{#each boxes as { x, y, width, height }, i (i)}
					{#if placed[i]}
						<text
							transform="translate({x + width / 2} {y + height / 2}) scale({width / 1024} {height /
								1024})"
						>
							{build.parts[i].part}
						</text>
					{/if}
				{/each}
			{/if}
		</svg>
	</div>

	{#if finished}
		{@render children()}
	{:else}
		<p class="ask">
			{asked === 1 ? 'Which part is missing?' : `Pick the ${asked} parts it is built from.`}
		</p>
		<div class="tiles" lang={tag}>
			{#each build.tiles as { part, meaning } (part)}
				{@const missed = wrong.includes(part)}
				{@const used = spent(part)}
				<button
					type="button"
					class="tap tile"
					class:wrong={missed}
					class:ll-shake={missed}
					class:correct={used}
					disabled={missed || used}
					onclick={() => pick(part)}
				>
					<span class="glyph">{part}</span>
					{#if meaning}<span class="gloss" lang="en">{meaning}</span>{/if}
				</button>
			{/each}
		</div>
		<button type="button" class="btn btn-ghost" onclick={reveal}>Show me</button>
	{/if}
</div>

<style>
	.builder {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.8rem;
	}

	.pad {
		width: min(100%, 12rem);
		aspect-ratio: 1;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius);
		background: var(--surface);
	}

	svg {
		display: block;
		width: 100%;
		height: 100%;
	}

	.slot {
		fill: var(--surface-alt);
		stroke: var(--border-strong);
		stroke-width: 6;
		stroke-dasharray: 22 18;
	}

	text {
		fill: var(--primary-strong);
		font-size: 1000px;
		text-anchor: middle;
		dominant-baseline: central;
	}

	.whole {
		font-size: 860px;
	}

	.stroke {
		--at: calc(var(--turn) * 0.11s);
		color: var(--primary-strong);
	}

	.stroke.given {
		color: var(--text-muted);
	}

	.outline {
		fill: currentColor;
		animation: show 0.01s calc(var(--at) + 0.22s) both;
	}

	.ink {
		fill: none;
		stroke: currentColor;
		stroke-width: 150;
		stroke-linecap: round;
		stroke-linejoin: round;
		stroke-dasharray: 1 3;
		animation: ink 0.22s var(--at) linear both;
	}

	.given .outline,
	.given .ink {
		animation: none;
	}

	@keyframes ink {
		from {
			stroke-dashoffset: 1.4;
		}
		to {
			stroke-dashoffset: 0;
		}
	}

	@keyframes show {
		from {
			opacity: 0;
		}
	}

	.ask {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.95rem;
	}

	.tiles {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 0.6rem;
		width: min(100%, 26rem);
	}

	.tile {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.15rem;
		min-width: 0;
		min-height: 4.4rem;
		padding: 0.4rem 0.2rem;
	}

	.tile.correct {
		border-color: var(--primary);
		background: var(--primary-soft);
	}

	.tile.wrong {
		border-color: var(--danger);
		background: var(--danger-soft);
	}

	.glyph {
		font-size: 1.9rem;
		line-height: 1.2;
	}

	.gloss {
		max-width: 100%;
		overflow: hidden;
		color: var(--text-muted);
		font-size: 0.72rem;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	@media (min-width: 48rem) {
		.pad {
			width: min(100%, 15rem);
		}
	}
</style>
