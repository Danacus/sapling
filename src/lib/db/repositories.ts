/**
 * The only way UI code touches the database: each `Backend` method,
 * forwarded to wherever the Rust core runs. The contract is `protocol.ts`.
 */
import { ready } from './backend';
import type { Backend, BackendMethod } from './protocol';

export {
	EXPORT_VERSION,
	type ConversationSummary,
	type ExportEnvelope,
	type LanguageProfile
} from './protocol';

function forward<M extends BackendMethod>(method: M): Backend[M] {
	const forwarded = async (...args: unknown[]): Promise<unknown> => {
		const backend = await ready();
		return (backend[method] as (...a: unknown[]) => Promise<unknown>)(...args);
	};
	return forwarded as unknown as Backend[M];
}

export const getProfile = forward('getProfile');
export const listProfiles = forward('listProfiles');
export const createProfile = forward('createProfile');
export const setActiveProfile = forward('setActiveProfile');
export const saveProfile = forward('saveProfile');

export const getAllItems = forward('getAllItems');
export const getItem = forward('getItem');
export const addWords = forward('addWords');
export const deleteItem = forward('deleteItem');

export const reviewCard = forward('reviewCard');
export const undoCardReview = forward('undoCardReview');
export const setCardStatus = forward('setCardStatus');
export const getReviewSettings = forward('getReviewSettings');
export const setReviewSettings = forward('setReviewSettings');
export const reviewQueue = forward('reviewQueue');
export const reviewDecks = forward('reviewDecks');

export const startPractice = forward('startPractice');
export const nextChallenge = forward('nextChallenge');
export const answerChallenge = forward('answerChallenge');
export const skipChallenge = forward('skipChallenge');
export const reportChallenge = forward('reportChallenge');
export const practiceClip = forward('practiceClip');
export const practiceSummary = forward('practiceSummary');

export const home = forward('home');
export const activity = forward('activity');

export const addText = forward('addText');
export const textBrief = forward('textBrief');
export const getTexts = forward('getTexts');
export const getText = forward('getText');
export const clipsFor = forward('clipsFor');
export const deleteText = forward('deleteText');
export const setTextMedia = forward('setTextMedia');

export const markWord = forward('markWord');
export const getKnownTerms = forward('getKnownTerms');
export const recordLookup = forward('recordLookup');
export const recordStudy = forward('recordStudy');
export const recordTextbookStudy = forward('recordTextbookStudy');
/** The segments an imported text is stored as. Touches no table. */
export const importSource = forward('importSource');
export const mergeTranscript = forward('mergeTranscript');

export const recordWriting = forward('recordWriting');
export const writingSession = forward('writingSession');

export const getConversations = forward('getConversations');
export const getConversation = forward('getConversation');
export const deleteConversation = forward('deleteConversation');

export const resetData = forward('resetData');
export const exportData = forward('exportData');
export const importData = forward('importData');
