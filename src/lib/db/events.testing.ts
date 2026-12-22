/** The generated event model, refined for writing events in tests. */
import type { EventType, LogRow, Payloads } from './generated/index';

export type { EventType } from './generated/index';

export interface SyncEvent extends LogRow {
	type: EventType;
}

export type PayloadFor<T extends EventType> = Payloads[T];

/** One local fact before it has an envelope. */
export type Fact = { [T in EventType]: { type: T; payload: PayloadFor<T> } }[EventType];
