import { TASK_KINDS } from './registry';
import { createRunner } from './runner';

export type { Task, TaskKind } from './registry';
export { isBusy } from './runner';
export type { TaskStatus, TaskStep } from './types';

export const {
	start: startTask,
	cancel: cancelTask,
	retry: retryTask,
	dismiss: dismissTask,
	list: listTasks,
	subscribe: subscribeTasks
} = createRunner(TASK_KINDS);
