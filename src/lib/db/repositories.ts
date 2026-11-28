/**
 * Repositories: the only sanctioned way for UI code to touch the database.
 *
 * Signatures speak `$lib/types` only, so the modules that import `$lib/db` do
 * not change when the storage underneath does, which is the whole reason this
 * seam exists.
 *
 * Every function here is one {@link Backend} method, forwarded: the contract is
 * `protocol.ts`, the implementation is the Rust core (`crates/sapling-db`)
 * beside the database, and this module is what a caller on the window thread
 * holds. A method's optional
 * trailing arguments are applied by the backend, so a call that leaves them out
 * gets the backend's clock, not this thread's.
 */
import { ready } from './backend';
import type { Backend, BackendMethod } from './protocol';

export { challengeOf } from './database';
export { activityByDay, localDay, previousDay, streakFrom } from './day';
export {
	EXPORT_VERSION,
	type ConversationSummary,
	type DailyActivity,
	type DeckDay,
	type ExportEnvelope,
	type LanguageProfile,
	type StudySession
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
export const upsertItems = forward('upsertItems');
export const deleteItem = forward('deleteItem');

/** Grades one word card; only the Review tab calls it. {@link Backend.reviewCard}. */
export const reviewCard = forward('reviewCard');
export const undoCardReview = forward('undoCardReview');
export const setCardStatus = forward('setCardStatus');
export const getReviewSettings = forward('getReviewSettings');
export const setReviewSettings = forward('setReviewSettings');
export const reviewQueue = forward('reviewQueue');
export const reviewDecks = forward('reviewDecks');

export const addToPool = forward('addToPool');
export const getPool = forward('getPool');
export const poolSize = forward('poolSize');
export const recordServe = forward('recordServe');
export const reportChallenge = forward('reportChallenge');
export const getChallengesByIds = forward('getChallengesByIds');

/**
 * Files one answered challenge — its result and its serve stamp — in one
 * transaction; {@link Backend.recordAnswer}. Never a review.
 */
export const recordAnswer = forward('recordAnswer');
export const addResult = forward('addResult');
export const overturnResult = forward('overturnResult');
export const recentResults = forward('recentResults');
export const getRatings = forward('getRatings');
export const getDailyActivity = forward('getDailyActivity');
/** Cards due, in the deck and mature at the end of each local day; {@link Backend.deckHistory}. */
export const deckHistory = forward('deckHistory');
/** Study time per mode and local hour; {@link Backend.studySessions}. */
export const studySessions = forward('studySessions');

export const addText = forward('addText');
export const getTexts = forward('getTexts');
export const getText = forward('getText');
export const clipsFor = forward('clipsFor');
export const cuesFor = forward('cuesFor');
export const deleteText = forward('deleteText');
export const setTextMedia = forward('setTextMedia');

export const markWord = forward('markWord');
export const getKnownTerms = forward('getKnownTerms');
export const recordLookup = forward('recordLookup');
/** One closed span of active study on a text; {@link Backend.recordStudy}. */
export const recordStudy = forward('recordStudy');
/** One closed span in the textbook page viewer; {@link Backend.recordTextbookStudy}. */
export const recordTextbookStudy = forward('recordTextbookStudy');
/**
 * What an imported text is and the segments it is stored as — one timed
 * segment per subtitle cue, one untimed segment per paragraph of prose. Answered by the Rust core without touching
 * a table; it goes through here because that is where the window reaches Rust.
 */
export const importSource = forward('importSource');
/** A recording's subtitles from speech and the screen, as SRT; {@link Backend.mergeTranscript}. */
export const mergeTranscript = forward('mergeTranscript');

/** Files one written character as a `write` card review; {@link Backend.recordWriting}. */
export const recordWriting = forward('recordWriting');
export const getCharacters = forward('getCharacters');
/** The characters to write now; {@link Backend.writingSession}. */
export const writingSession = forward('writingSession');

export const addConversation = forward('addConversation');
export const addExchange = forward('addExchange');
export const getConversations = forward('getConversations');
export const getConversation = forward('getConversation');
export const deleteConversation = forward('deleteConversation');

export const resetData = forward('resetData');
export const exportData = forward('exportData');
export const importData = forward('importData');
