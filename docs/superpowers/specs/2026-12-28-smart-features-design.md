# Batch 2: smart features

Date: 2026-12-28. The user asked to build everything without asking back: all choices below were made by Claude.

**Constraints verified on this machine:** the app does not download models automatically. Windows on this machine only has English and Japanese OCR packs installed. LM Studio has a chat model, but no embedding model.

| Code | Approach |
|---|---|
| FIND-5 | Natural-language queries (Vietnamese, English) are converted into existing search syntax (`ext:`, `size:`, `dm:`, name). Rule-based, no model. Shows each parsed filter as removable; applied only when the user clicks. |
| FIND-6 | Semantic search via a **local** model server (LM Studio, Ollama: `/v1/embeddings`), calling `127.0.0.1` only. Off by default; if no model is configured, clearly explains how to enable it. Replaces ONNX Runtime from the original design to avoid bundling a multi-hundred-MB model. |
| FIND-7 | "Search text in images" button: Windows OCR runs in a helper process, caching results by path, size, and modified date. Matches without accents, so the English engine can still find Vietnamese text approximately. |
| OPS-16 | Rules: old installers, content-identical `(1)` copies, empty folders, old loose files grouped by type. Review screen has checkboxes; runs only when clicking Apply, using the standard undoable delete and move paths. |
| PREV-7 | Summarization: local chat model if enabled, otherwise extracts key sentences. Related files: same folder, keyword matching; no model required. |
