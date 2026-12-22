<script lang="ts">
	import { exportData, importData } from '$lib/db';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	const exporting = new Action('Could not export your data.');
	const importing = new Action('Could not import that file.');

	function backupFilename(): string {
		const now = new Date();
		const two = (n: number) => String(n).padStart(2, '0');
		return `language-learning-backup-${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}.json`;
	}

	const exportBackup = () =>
		exporting.run(async () => {
			const url = URL.createObjectURL(new Blob([await exportData()], { type: 'application/json' }));
			const anchor = document.createElement('a');
			anchor.href = url;
			anchor.download = backupFilename();
			document.body.appendChild(anchor);
			anchor.click();
			anchor.remove();
			URL.revokeObjectURL(url);
			return 'Downloaded';
		});

	async function importBackup(event: Event & { currentTarget: HTMLInputElement }) {
		const input = event.currentTarget;
		const file = input.files?.[0];
		if (
			file &&
			confirm('Importing a backup replaces all current progress on this device. Continue?')
		) {
			await importing.run(async () => {
				await importData(await file.text());
				location.reload();
			});
		}
		input.value = '';
	}
</script>

<SectionCard title="Data" icon="archive" delay={200}>
	<div class="actions-row export">
		<button type="button" class="btn btn-primary" onclick={exportBackup}>Export progress</button>
		<InlineStatus status={exporting.status} message={exporting.message} />
	</div>

	<div class="field">
		<label class="label" for="settings-import-progress">Import progress</label>
		<input
			id="settings-import-progress"
			class="input"
			type="file"
			accept="application/json"
			onchange={importBackup}
			disabled={importing.busy}
		/>
		<p class="hint">Replaces everything on this device.</p>
		<InlineStatus status={importing.status} message={importing.message} />
	</div>
</SectionCard>

<style>
	.export {
		margin-bottom: 1.25rem;
	}
</style>
