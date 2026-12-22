/** The sync Worker this build talks to; without one, sync does not exist. Read by Vite at build time. */
export const SYNC_URL: string | undefined =
	(import.meta.env.VITE_SYNC_URL as string | undefined)?.trim() || undefined;
