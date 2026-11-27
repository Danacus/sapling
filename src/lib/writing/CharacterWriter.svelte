<!--
  One character to write, drawn by hanzi-writer at a ladder level (`levels.ts`).
  It emits the outcome — mistakes, and whether a hint or the answer was shown —
  and writes nothing; the page files it. Stroke data comes from hanzi-writer's
  own CDN loader, so offline a character may not load: `onunavailable` says so
  and nothing is emitted for it.
-->
<script lang="ts">
	import HanziWriter from 'hanzi-writer';

	import { levelSetup } from './levels';

	interface Props {
		character: string;
		level: number;
		onresult: (outcome: { mistakes: number; hinted: boolean }) => void;
		onunavailable: () => void;
	}

	let { character, level, onresult, onunavailable }: Props = $props();

	let box = $state<HTMLDivElement | undefined>(undefined);
	let ready = $state(false);
	let finished = $state(false);
	let writer: HanziWriter | undefined;
	let mistakes = 0;
	let hinted = false;

	const setup = $derived(levelSetup(level));

	function color(name: string, fallback: string): string {
		const value = box ? getComputedStyle(box).getPropertyValue(name).trim() : '';
		return value || fallback;
	}

	function finish() {
		if (finished) return;
		finished = true;
		onresult({ mistakes, hinted });
	}

	$effect(() => {
		const target = box;
		const { demo, outline, hintAfter } = setup;
		const char = character;
		if (!target) return;
		mistakes = 0;
		hinted = false;
		finished = false;
		ready = false;
		let live = true;
		const size = Math.min(target.clientWidth || 280, 320);
		const instance = HanziWriter.create(target, char, {
			width: size,
			height: size,
			padding: 12,
			showOutline: outline,
			showCharacter: false,
			strokeColor: color('--text', '#26301f'),
			outlineColor: color('--border', '#ddd3bd'),
			highlightColor: color('--accent', '#a34822'),
			drawingColor: color('--primary', '#3c7030'),
			onLoadCharDataSuccess: () => {
				if (live) ready = true;
			},
			onLoadCharDataError: () => {
				if (live) onunavailable();
			}
		});
		writer = instance;

		const quiz = () =>
			instance.quiz({
				showHintAfterMisses: hintAfter,
				onMistake: (stroke) => {
					mistakes = stroke.totalMistakes;
					if (hintAfter !== false && stroke.mistakesOnStroke >= hintAfter) hinted = true;
				},
				onComplete: (summary) => {
					mistakes = summary.totalMistakes;
					if (live) finish();
				}
			});
		void (demo ? instance.animateCharacter({ onComplete: () => live && quiz() }) : quiz());

		return () => {
			live = false;
			instance.cancelQuiz();
			target.replaceChildren();
			writer = undefined;
		};
	});

	/** Gives up: the answer is drawn, and the practice counts as hinted. */
	function reveal() {
		if (!writer || finished) return;
		hinted = true;
		writer.cancelQuiz();
		void writer.animateCharacter({ onComplete: finish });
	}
</script>

<div class="writer">
	<div class="pad">
		<svg class="grid" viewBox="0 0 100 100" aria-hidden="true">
			<path d="M0 50H100M50 0V100M0 0L100 100M100 0L0 100" />
		</svg>
		<div
			class="canvas"
			bind:this={box}
			role="img"
			aria-label={`Writing pad for the missing character, ${setup.name.toLowerCase()}`}
		></div>
	</div>
	<p class="level">{setup.name}</p>
	<button type="button" class="btn btn-ghost" disabled={!ready || finished} onclick={reveal}>
		Show me
	</button>
</div>

<style>
	.writer {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.6rem;
	}

	.pad {
		position: relative;
		width: min(100%, 20rem);
		aspect-ratio: 1;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius);
		background: var(--surface);
		touch-action: none;
	}

	.grid {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		pointer-events: none;
	}

	.grid path {
		fill: none;
		stroke: var(--border);
		stroke-width: 0.4;
		stroke-dasharray: 2 2;
	}

	.canvas {
		position: relative;
		display: grid;
		place-items: center;
		width: 100%;
		height: 100%;
	}

	.level {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.85rem;
	}
</style>
