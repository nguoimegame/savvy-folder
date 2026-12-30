import { useRef } from "react";
import { t } from "../i18n";
import { useWindowEvent } from "../lib/hooks";
import { type Layout, LAYOUTS } from "../listing/layouts";
import { translate } from "../nav/hotkeys";
import type { AppApi } from "./useApp";

/** Views ordered from smallest to largest. */
const ZOOM_STEPS: Layout[] = ["content", "tiles", "compact", "details", "list", "medium", "large", "xlarge"];
const WHEEL_NOTCH = 100;

/** Window-wide shortcuts, mouse side buttons, and Ctrl+wheel. */
export function useShortcuts({ ipc, prefs, changePrefs, settingsOpen, setSettingsOpen, dialogs, dual, selection, explorer, actions }: AppApi) {
  const {
    path, atHome, onMap, searching, rows, selected, layout, choose, request, failed,
    newTab, newWindow, closeActiveTab, reopenTab, stepTab, reload, search, closeSearch, back, forward, up,
  } = explorer;
  const { ops, copyPaths, queuePaste, askDestroy, startRename } = actions;

  /** Command matching the key, if that key currently targets files. */
  const fileKey = (e: KeyboardEvent): (() => void) | undefined => {
    if (atHome || settingsOpen || e.repeat || e.defaultPrevented || e.metaKey) return;
    if (e.altKey) {
      if (e.shiftKey && e.key.toLowerCase() === "p") return () => changePrefs({ details: !prefs.details });
      const session = rows.session;
      if (e.key !== "Enter" || e.ctrlKey || onMap || session === undefined || !selected.size) return;
      return () => void ipc.fileProperties(session, [...selected]).catch(failed);
    }
    // Inside inputs, dialogs, or the Details pane, these keys belong to text.
    if ((e.target as HTMLElement).closest?.(`input, textarea, select, iframe, [role=dialog], [role=menu], aside[aria-label='${t("Chi tiết")}']`)) return;
    const key = e.key.toLowerCase();
    if (e.ctrlKey) {
      if (e.shiftKey) {
        if (key === "c") return onMap ? undefined : copyPaths;
        if (key === "v") return queuePaste;
        return key === "n" ? () => ops.create(true) : undefined;
      }
      if (key === "c") return () => ops.copy(false);
      if (key === "x") return () => ops.copy(true);
      if (key === "v") return () => ops.paste();
      if (key === "z") return ops.undo;
      if (key === "y") return ops.redo;
      return;
    }
    if (e.shiftKey) return key === "delete" && !onMap ? askDestroy : undefined;
    if (key === "delete") return () => ops.remove();
    if (key === "f2") return startRename;
  };

  // Global shortcuts. Also block WebView2 keys: F5 reloads the page, Ctrl+F opens browser find.
  const shortcut = (raw: KeyboardEvent) => {
    let e = raw;
    if (!settingsOpen && !dialogs.asking) {
      const to = translate(raw, prefs.keys ?? {});
      if (!to) return raw.preventDefault();
      if (to !== raw) {
        const { code, metaKey, repeat, isComposing, defaultPrevented, target } = raw;
        const held = { code, metaKey, repeat, isComposing, defaultPrevented, target };
        e = { ...held, ...to, preventDefault: () => raw.preventDefault(), stopPropagation: () => raw.stopPropagation() } as KeyboardEvent;
      }
    }
    const key = e.key.toLowerCase();
    const target = e.target as HTMLElement;
    const typing = !!target.closest?.("input, textarea, select, [role=dialog]");
    // Windows sends AltGr as Ctrl+Alt; that is character input, not a shortcut.
    const ctrl = e.ctrlKey && !e.altKey;
    const alt = e.altKey && !e.ctrlKey;
    if (dialogs.asking) {
      const inside = !!target.closest?.("[role=dialog]");
      // Still block WebView2 keys; if focus escapes outside, no key reaches what is behind.
      const browser = key === "f3" || key === "f5" || (ctrl && "defgklnprtw".includes(key)) || (alt && key.startsWith("arrow"));
      if (browser || !inside) e.preventDefault();
      if (inside) return;
      e.stopPropagation();
      if (key === "escape") dialogs.closeAll();
      if (key === "tab") document.querySelector<HTMLElement>("[role=dialog] input, [role=dialog] button.secondary")?.focus();
      return;
    }
    // While Settings or a menu is open, still block WebView2 keys without acting on what is behind.
    const inMenu = !!target.closest?.("[role=menu]");
    const run = (action: () => void) => {
      e.preventDefault();
      if (!settingsOpen && !inMenu) action();
    };
    // When the second pane is active, file and navigation keys belong to it.
    if (dual.shown && !typing && !inMenu && !settingsOpen && !e.metaKey) {
      if (dual.shown.active && dual.pane.current?.key(e)) return e.preventDefault();
      if (!dual.shown.active && key === "f6" && !e.ctrlKey && !e.altKey) return run(() => dual.send(e.shiftKey));
    }
    const digit = ctrl && e.shiftKey ? /^Digit([1-9])$/.exec(e.code)?.[1] : undefined;
    const picked = digit && (Object.keys(LAYOUTS) as Layout[]).find((name) => LAYOUTS[name].digit === digit);
    if (picked && !atHome) return run(() => choose({ layout: picked }));
    const onFile = fileKey(e);
    if (onFile) run(onFile);
    else if (ctrl && e.shiftKey && key === "p") run(() => dialogs.ask("palette", true));
    else if (ctrl && e.shiftKey && key === "t") run(reopenTab);
    else if (ctrl && e.shiftKey && key === "d") run(dual.toggle);
    else if (selection.peeking && !typing && (key === "escape" || key === " ")) run(() => selection.setPeeking(false));
    else if (ctrl && key === "t") run(() => newTab(path));
    else if (ctrl && key === "n" && !e.shiftKey) run(() => newWindow(path));
    else if (ctrl && key === "w") run(closeActiveTab);
    else if (ctrl && key === "tab") run(() => stepTab(e.shiftKey ? -1 : 1));
    else if (key === "f5" || (ctrl && key === "r")) run(reload);
    else if ((ctrl && (key === "f" || key === "e")) || key === "f3") run(searching ? search : () => request("filter"));
    else if (ctrl && key === "k") run(search);
    else if (key === "f4" && !alt && !ctrl) run(() => request("address"));
    else if (key === "f11") run(() => void ipc.toggleFullscreen().catch(failed));
    else if ((ctrl && key === "l") || (alt && key === "d")) run(() => request("address"));
    else if (alt && key === "arrowleft") run(back);
    else if (alt && key === "arrowright") run(forward);
    else if (alt && key === "arrowup") run(up);
    else if (key === "escape" && settingsOpen) {
      e.preventDefault();
      setSettingsOpen(false);
    } else if (key === "escape" && searching && !e.isComposing && (!typing || target.closest(".search"))) run(closeSearch);
    else if (key === "backspace" && !typing && !settingsOpen) run(up);
  };
  // Capture before the list so Esc closes Settings instead of clearing selection.
  useWindowEvent("keydown", shortcut, { capture: true });

  // Mouse side buttons.
  const sideButton = (e: MouseEvent) => {
    if (e.button !== 3 && e.button !== 4) return;
    e.preventDefault();
    if (e.type === "mouseup" && !settingsOpen && !document.querySelector(".confirm")) (e.button === 3 ? back : forward)();
  };
  useWindowEvent("mousedown", sideButton);
  useWindowEvent("mouseup", sideButton);

  // Ctrl+wheel: change view size like File Explorer, and prevent WebView2 from zooming the page.
  const rolled = useRef(0);
  const zoom = (e: WheelEvent) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    if (atHome || onMap || settingsOpen || dialogs.asking) return;
    // Touchpads send many small deltas: accumulate a full mouse notch before changing.
    rolled.current += e.deltaY;
    if (Math.abs(rolled.current) < WHEEL_NOTCH) return;
    const to = ZOOM_STEPS[ZOOM_STEPS.indexOf(layout) - Math.sign(rolled.current)];
    rolled.current = 0;
    if (to) choose({ layout: to });
  };
  useWindowEvent("wheel", zoom, { passive: false });
}
