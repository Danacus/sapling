import { asrModelTask } from './kinds/asr-model';
import { captionsTask } from './kinds/captions';
import { readGenerateTask } from './kinds/read-generate';
import { topUpTask } from './kinds/top-up';
import { transcribeTask } from './kinds/transcribe';
import { ttsModelTask } from './kinds/tts-model';
import type { TaskRecord } from './types';

/** Every kind; one that is not listed does not exist to `startTask`. */
export const TASK_KINDS = {
	'top-up': topUpTask,
	'read-generate': readGenerateTask,
	captions: captionsTask,
	transcribe: transcribeTask,
	'tts-model': ttsModelTask,
	'asr-model': asrModelTask
} as const;

export type TaskKind = keyof typeof TASK_KINDS;

export type Task = TaskRecord<TaskKind>;
