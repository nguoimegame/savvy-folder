import { useRef } from "react";
import { t } from "../i18n";
import { useWindowEvent } from "../lib/hooks";
import { type Layout, LAYOUTS } from "../listing/layouts";
import { translate } from "../nav/hotkeys";
import type { AppApi } from "./useApp";

/** Các kiểu xem từ nhỏ tới lớn. */
const ZOOM_STEPS: Layout[] = ["content", "tiles", "compact", "details", "list", "medium", "large", "xlarge"];
const WHEEL_NOTCH = 100;

/** Phím tắt, nút bên hông chuột và Ctrl lăn chuột của cả cửa sổ. */
export function useShortcuts({ ipc, prefs, changePrefs, settingsOpen, setSettingsOpen, dialogs, dual, selection, explorer, actions }: AppApi) {
  const {
    path, atHome, onMap, searching, rows, selected, layout, choose, request, failed,
    newTab, newWindow, closeActiveTab, reopenTab, stepTab, reload, search, closeSearch, back, forward, up,
  } = explorer;
  const { ops, copyPaths, queuePaste, askDestroy, startRename } = actions;

  /** Lệnh ứng với phím, nếu phím đó đang dành cho file. */
  const fileKey = (e: KeyboardEvent): (() => void) | undefined => {
    if (atHome || settingsOpen || e.repeat || e.defaultPrevented || e.metaKey) return;
    if (e.altKey) {
      if (e.shiftKey && e.key.toLowerCase() === "p") return () => changePrefs({ details: !prefs.details });
      const session = rows.session;
      if (e.key !== "Enter" || e.ctrlKey || onMap || session === undefined || !selected.size) return;
      return () => void ipc.fileProperties(session, [...selected]).catch(failed);
    }
    // Trong ô nhập, hộp thoại hay khung Chi tiết thì các phím này là của chữ.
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

  // Phím tắt chung. Chặn cả phím của WebView2: F5 tải lại trang, Ctrl F mở ô tìm của trình duyệt.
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
    // Windows gửi AltGr thành Ctrl+Alt; đó là gõ ký tự, không phải phím tắt.
    const ctrl = e.ctrlKey && !e.altKey;
    const alt = e.altKey && !e.ctrlKey;
    if (dialogs.asking) {
      const inside = !!target.closest?.("[role=dialog]");
      // Vẫn chặn phím của WebView2; con trỏ lọt ra ngoài thì không phím nào tới được phía sau.
      const browser = key === "f3" || key === "f5" || (ctrl && "defgklnprtw".includes(key)) || (alt && key.startsWith("arrow"));
      if (browser || !inside) e.preventDefault();
      if (inside) return;
      e.stopPropagation();
      if (key === "escape") dialogs.closeAll();
      if (key === "tab") document.querySelector<HTMLElement>("[role=dialog] input, [role=dialog] button.secondary")?.focus();
      return;
    }
    // Đang mở Cài đặt hay menu thì vẫn chặn phím của WebView2 nhưng không làm gì phía sau.
    const inMenu = !!target.closest?.("[role=menu]");
    const run = (action: () => void) => {
      e.preventDefault();
      if (!settingsOpen && !inMenu) action();
    };
    // Khung thứ hai đang được dùng thì phím file và phím đi lại là của nó.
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
  // Bắt trước danh sách, để Esc đóng Cài đặt chứ không bỏ chọn.
  useWindowEvent("keydown", shortcut, { capture: true });

  // Nút bên hông chuột.
  const sideButton = (e: MouseEvent) => {
    if (e.button !== 3 && e.button !== 4) return;
    e.preventDefault();
    if (e.type === "mouseup" && !settingsOpen && !document.querySelector(".confirm")) (e.button === 3 ? back : forward)();
  };
  useWindowEvent("mousedown", sideButton);
  useWindowEvent("mouseup", sideButton);

  // Ctrl lăn chuột: đổi cỡ như File Explorer, và không để WebView2 phóng to cả trang.
  const rolled = useRef(0);
  const zoom = (e: WheelEvent) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    if (atHome || onMap || settingsOpen || dialogs.asking) return;
    // Bàn rê gửi nhiều nấc nhỏ: gom đủ một nấc chuột rồi mới đổi.
    rolled.current += e.deltaY;
    if (Math.abs(rolled.current) < WHEEL_NOTCH) return;
    const to = ZOOM_STEPS[ZOOM_STEPS.indexOf(layout) - Math.sign(rolled.current)];
    rolled.current = 0;
    if (to) choose({ layout: to });
  };
  useWindowEvent("wheel", zoom, { passive: false });
}
