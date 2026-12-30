# Context menu: plan

**Goal:** The app renders its own context menu, with third-party app commands loaded in the background.
**Spec:** `docs/superpowers/specs/2026-12-25-context-menu-design.md`
**Approach:** implement directly in this session; do not commit until asked.

## Review Focus
- Right-clicking multiple files in rapid succession: do not queue loads, and do not run a stale menu's command on a new file.
- Listing refreshes while the menu is open: close the menu, do not act on an `id` whose meaning changed.
- Opening a file right after app launch: do not wait for extensions to load.
- Esc inside the menu in search results: closes only the menu, not search.
- Broken or unusual extension icon: drop the icon, still show the command.

### Task 1: helper process (`crates/shell`)
- [x] Tests (`tests/menu.rs`): `loads_only_commands_the_app_lacks`, `runs_a_loaded_command`, `refuses_a_released_or_replaced_menu`, `opening_does_not_wait_for_the_menu`, `skips_loads_nobody_waits_for`, `properties_of_a_missing_file_is_not_found`.
- [x] `Request { action: Action, paths, at }`; `Action = List | Show | Load { token } | Invoke { token, id } | Release { token } | Open | Properties`.
- [x] `MenuItem { id, title, separator, disabled, checked, icon: Option<String>, children }`; icon is a PNG data URL (`src/icon.rs`).
- [x] `ShellHost::{load(paths) -> LoadedMenu { token, items }, invoke(token, id) -> MenuOutcome, release(token), properties(paths)}`; `open` and `properties` use a second process (`--direct`).

### Task 2: Tauri commands
- [x] `menu_load(session, ids)`, `menu_run(session, ids, token, item)`, `menu_release(token)`, `file_properties(session, ids)`; `space_menu_load(session, id)`, `space_menu_run(session, id, token, item)`, `space_properties(session, id)`.

### Task 3: UI (`ui/src/menu`)
- [x] `Menu.tsx`: `Menu({ at, label, entries, onClose })`. Tests in `Menu.test.tsx`: keyboard navigation, submenus, flipping near viewport edges, closing on outside click, restoring focus.
- [x] `ItemMenu.tsx`: add Properties, Other apps, Show more options; load, run, and release menu. `BlankMenu.tsx` uses `Menu`.
- [x] Wire into `App`, `FileTable` (with position), and `SpaceMap`. Update old tests: the legacy path sits behind "Show more options…".

### Task 4: verification
- [x] Full Rust and UI test suites, release build, `scripts/gate-menu.mjs` measuring click-to-paint time; verify in the real app.
