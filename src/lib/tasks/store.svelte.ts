import { isBusy, listTasks, subscribeTasks, type Task, type TaskKind } from './index';

let tasks = $state.raw<Task[]>(listTasks());
let hidden = $state(false);

subscribeTasks((next) => {
	tasks = next;
});

/** The runner's records, reactive. A page reads them here and keeps none of its own. */
export const taskStore = {
	get tasks(): Task[] {
		return tasks;
	},
	get running(): Task[] {
		return tasks.filter(isBusy);
	},
	latestOf(kind: TaskKind): Task | undefined {
		return tasks.findLast((task) => task.kind === kind);
	},
	byId(id: string | undefined): Task | undefined {
		return tasks.find((task) => task.id === id);
	},
	get hidden(): boolean {
		return hidden;
	},
	setHidden(value: boolean): void {
		hidden = value;
	}
};
