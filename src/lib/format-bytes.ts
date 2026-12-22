/** Decimal units. A size that is not zero never reads as zero. */
export function formatBytes(bytes: number): string {
	if (!(bytes > 0)) return '0 kB';
	if (bytes < 1e6) return `${Math.max(1, Math.round(bytes / 1e3))} kB`;
	return `${Math.round(bytes / 1e6)} MB`;
}
