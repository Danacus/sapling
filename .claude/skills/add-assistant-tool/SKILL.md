---
name: add-assistant-tool
description: >
  Add a capability to Sapling's chat assistant — a new tool the LLM can call to
  read or change learner state. Use when asked to give the assistant/chat a new
  ability, add an assistant tool, or extend what the chat can do
  (e.g. "let the assistant set a daily goal", "add a search_words tool").
argument-hint: [tool_name]
---

# Adding an assistant tool

In `crates/sapling-llm/`:

1. `src/tools.rs`: a `ToolName` variant, also in `ToolName::ALL`; a params struct; the executor.
2. `prompts/tool-<kebab-name>.txt`: what it does and when to use it. A destructive tool says to confirm first.
3. A test over `TestStore`, a real in-memory core: the effect, and each failure.

Rules:

- A domain failure is a returned result the model can read, never an error.
- Return only what the model needs to answer.
- Conversation offers `add_words` only. A new tool belongs to the chat alone.

A tool reads and writes through the `Store` handle, by `Backend` method name. If no method fits, add one to the core (`core.md`); nothing else needs wiring.

Gates: `pnpm core:test`, `pnpm core:check`, `pnpm check`, `pnpm test`. Then ask for it in the real chat: mock mode does not show whether the model picks the tool.
