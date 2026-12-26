---
name: basalt-qwen-orchestration
description: >-
  Orchestrate local Qwen4-35B-A3B on Basalt via the `basalt-qwen` MCP server
  (`qwen_ask`, `qwen_write_file`, `qwen_edit_file`) to minimize cloud orchestrator
  token usage during heavy implementation, refactoring, and codebase analysis.
---

# Basalt Qwen4-35B-A3B Orchestration Workflow

When the `basalt-qwen` MCP tools (`qwen_ask`, `qwen_write_file`, `qwen_edit_file`) are available, act as a **lean orchestrator** and delegate heavy reading, drafting, boilerplate, and multi-file implementation to local Qwen4-35B-A3B.

## Core Token-Saving Rules

1. **Pass file paths, not file contents.**
   - Do not read large reference files into your own context just to summarize or port them.
   - Pass their paths via `input_files` to `qwen_ask`, `qwen_write_file`, or `qwen_edit_file`; the MCP server reads them directly from disk.
2. **Write directly to disk via `qwen_write_file` / `qwen_edit_file`.**
   - Never ask `qwen_ask` to print a full file so you can re-emit it with `write_file`.
   - Give Qwen a crisp, unambiguous spec (types, signatures, imports, styling tokens, error handling) and let `qwen_write_file` / `qwen_edit_file` write directly to disk.
3. **Keep Qwen's reasoning enabled internally, hidden from your context.**
   - Leave `include_reasoning` at `false` (default) so Qwen reasons deeply locally while only the final output/summary enters your context.
4. **Stay the sole verifier and architect.**
   - You own architecture, module boundaries, API contracts, running builds/tests, and fixing subtle cross-file issues.
   - When a build or test fails, pass the compact compiler error + `target_file` back to `qwen_edit_file` (or fix tiny 1–3 line typos directly yourself).
5. **Respect single-GPU concurrency.**
   - Basalt runs on a single RTX 5050 Laptop (8 GB VRAM). Send Qwen MCP calls **sequentially** (or at most 1–2 at a time) rather than flooding Basalt with large parallel batches.
