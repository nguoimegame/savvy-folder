# Address bar (1B) Implementation Plan

**Goal:** NAV-8 through NAV-13.
**Spec:** docs/superpowers/specs/2026-12-28-address-bar-design.md
**Execution:** implement in this session, TDD, commit per task.

## Review Focus
- Fast typing: late suggestions for older text must not overwrite newer text.
- Switching tabs while an address is being resolved: must not navigate the wrong tab.
- Non-existent `%BIẾN%`, string containing only `%`.
- Broken shortcut or deleted target: open as before, Windows reports the error.
- Mouse buttons 4/5 while Settings is open: do nothing.

## Task 1: backend
`crates/shell/src/paths.rs`: `shell_folder(&str) -> Result<PathBuf, SfeError>`, `link_target(&Path) -> Option<PathBuf>`.
`src-tauri/src/nav.rs`: commands `resolve_address(text) -> String`, `suggest(text, show_hidden) -> Vec<Named{name,path}>`, `subfolders(path, show_hidden) -> Vec<Named>`, `link_folder(session, id) -> Option<String>`.
Tests: environment variables, parent/prefix splitting, hidden filtering, real created shortcut target.

## Task 2: address input
`ui/src/nav/typed.ts` (load/add, 20), `ui/src/nav/AddressInput.tsx`; `TopBar` accepts `suggest(text)`, `onGo` for breadcrumbs, `onTyped(text)` for typed text.

## Task 3: `›` menu, Back history, mouse buttons, shortcuts
`useHistory.jump(h, delta)`; `TopBar` adds menu; `App` adds mouseup 3/4 and `open()` calls `linkFolder` for `lnk` extension.
