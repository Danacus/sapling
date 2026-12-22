import { studyTracker, type StudySpan } from '$lib/reading';
import { syncRemotes } from '$lib/remotes';

const INPUTS = ['pointerdown', 'keydown', 'wheel', 'scroll', 'touchstart'] as const;

/** Records study time for as long as the calling component is mounted. */
export function trackStudy(
	write: (span: StudySpan) => Promise<unknown>,
	playing: () => boolean = () => false
): void {
	$effect(() => {
		const visible = () => document.visibilityState === 'visible';
		const tracker = studyTracker({
			now: Date.now,
			visible: visible(),
			write: (span) => void write(span).catch(() => {})
		});
		const listening = new AbortController();
		const { signal } = listening;
		for (const kind of INPUTS) {
			window.addEventListener(kind, () => tracker.signal({ kind: 'input' }), {
				capture: true,
				passive: true,
				signal
			});
		}
		document.addEventListener(
			'visibilitychange',
			() => tracker.signal({ kind: 'visible', visible: visible() }),
			{ signal }
		);
		window.addEventListener('pagehide', () => tracker.signal({ kind: 'leave' }), { signal });
		const tick = setInterval(() => tracker.signal({ kind: 'tick' }), 15_000);
		$effect(() => tracker.signal({ kind: 'playing', playing: playing() }));

		return () => {
			clearInterval(tick);
			listening.abort();
			tracker.signal({ kind: 'leave' });
			// The span's write was posted first, so this pass reads it.
			void syncRemotes();
		};
	});
}
