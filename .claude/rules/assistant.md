---
paths:
  - "src/routes/chat/**"
  - "src/routes/converse/**"
  - "crates/sapling-llm/src/tools.rs"
  - "crates/sapling-llm/src/chat.rs"
  - "crates/sapling-llm/src/conversation.rs"
---

# Assistant and conversation

- The loop and the tools are Rust. A conversation turn is an id and what the learner typed; the core holds the transcript. The chat is not stored, so its page passes the turns on screen.
- `add_words` is the only way a word enters the library, whatever screen asks for it. It skips a word that is already there (same term and reading).
- A tool's domain failure is a result the model reads, not an error. Tool rounds are capped, and the last round has no tools.
- Conversation offers `add_words` only. The unit stored is one exchange, ending on the teacher's line; a failed turn stores nothing.
- A correction travels beside the spoken line, never inside it. `heard` is for a line that needed no correction.
- The learner sees the scenario's goal and never its hidden complication.
- `diff.ts` is presentation and stays TypeScript.

To add a tool, use the `add-assistant-tool` skill.
