/**
 * YouTube's `onError` codes as sentences. 153 is a missing referer: every embed served from
 * `tauri://localhost`.
 */

export function playerErrorMessage(code: number): string {
	switch (code) {
		case 2:
			// "Invalid parameter" — in practice an id the API refuses to look up.
			return 'YouTube did not recognise that video.';
		case 5:
			return 'YouTube could not play this video in its player.';
		case 100:
			return 'That video is no longer on YouTube.';
		case 101:
		case 150:
			return 'The owner of that video does not allow it to be played outside YouTube.';
		case 153:
			return 'YouTube would not start its player here (configuration error 153).';
		default:
			return `The YouTube player stopped with error ${code}.`;
	}
}
