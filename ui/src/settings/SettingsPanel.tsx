import { ModelPage } from "./ModelPage";
import { ShortcutsPage } from "./ShortcutsPage";
import { CommandsPage } from "./CommandsPage";
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Icon, type IconName } from "../Icon";
import type { AiView, Ipc, SfeError, Theme, ThemeList, UserCommand } from "../ipc";
import { ThemePicker } from "../theme/ThemePicker";
import { MenuSettings } from "./MenuSettings";
import { Group, Line, Switch } from "./parts";
import type { Prefs } from "./prefs";
import type { DefaultExplorer } from "./useDefaultExplorer";

interface Props {
  ipc: Ipc;
  open: boolean;
  /** Thư mục đang xem, để thêm nhanh vào danh sách AI được đọc. */
  currentFolder: string;
  onClose(): void;
  onTheme?(theme: Theme): void;
  userCommands?: UserCommand[];
  onUserCommands?(commands: UserCommand[]): void;
  explorer?: DefaultExplorer;
  prefs?: Prefs;
  onPrefs?(prefs: Prefs): void;
}

interface Page {
  id: string;
  title: string;
  icon: IconName;
  /** Có lỗi cần xem ở trang này. */
  alert?: boolean;
  body: ReactNode;
}

/** Luôn nằm trong trang (chỉ ẩn đi), vì bộ chọn giao diện bên trong áp theme ngay khi mở app. */
export function SettingsPanel({ ipc, open, currentFolder, onClose, onTheme, explorer, prefs, onPrefs, userCommands = [], onUserCommands }: Props) {
  const [ai, setAi] = useState<AiView>();
  const [typed, setTyped] = useState("");
  const [viewers, setViewers] = useState<ThemeList["problems"]>([]);
  const [problem, setProblem] = useState("");
  const [copied, setCopied] = useState<"" | "ok" | "failed">("");
  const [shown, setShown] = useState("look");
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      void ipc.aiSettings().then(setAi);
      void ipc.extensionProblems().then(setViewers);
    }
    setProblem("");
    setCopied("");
  }, [ipc, open]);

  // Con trỏ vào hộp thoại lúc mở, về chỗ cũ lúc đóng.
  useEffect(() => {
    if (!open) return;
    const before = document.activeElement as HTMLElement | null;
    box.current!.querySelector<HTMLElement>("[role=tab][aria-selected=true]")!.focus();
    return () => before?.focus({ preventScroll: true });
  }, [open]);

  const change = (request: Promise<AiView>) => {
    setProblem("");
    request.then(setAi, (e: SfeError) => setProblem(e.message));
  };
  const config = () =>
    JSON.stringify({ mcpServers: { "smart-file-explorer": { command: ai?.mcpCommand, args: ["mcp"] } } }, null, 2);

  const pages: Page[] = [
    {
      id: "look",
      title: "Giao diện",
      icon: "image",
      body: <ThemePicker ipc={ipc} onTheme={onTheme} />,
    },
  ];
  if (prefs) {
    const toggle = (key: "hideExt" | "showSystem" | "checkboxes" | "details", title: string, note?: string) => (
      <Switch title={title} note={note} checked={prefs[key]} onChange={(on) => onPrefs?.({ ...prefs, [key]: on })} />
    );
    pages.push(
      {
        id: "view",
        title: "Hiển thị",
        icon: "eye",
        body: (
          <>
            <Group title="Danh sách file">
              {toggle("hideExt", "Ẩn đuôi file")}
              {toggle("showSystem", "Hiện file hệ thống", "Cần bật cả Hiện file ẩn.")}
              {toggle("checkboxes", "Ô đánh dấu để chọn")}
            </Group>
            <Group title="Bố cục">{toggle("details", "Khung chi tiết bên phải", "Bật, tắt nhanh bằng Alt Shift P.")}</Group>
          </>
        ),
      },
      {
        id: "menu",
        title: "Menu chuột phải",
        icon: "list",
        body: <MenuSettings hidden={prefs.menuHidden} onChange={(menuHidden) => onPrefs?.({ ...prefs, menuHidden })} />,
      },
    );
  }
  if (prefs) pages.push({ id: "keys", title: "Phím tắt", icon: "list", body: <ShortcutsPage keys={prefs.keys ?? {}} onChange={(keys) => onPrefs?.({ ...prefs, keys })} /> });
  pages.push({ id: "commands", title: "Lệnh tự đặt", icon: "app", body: <CommandsPage ipc={ipc} commands={userCommands} onChange={(next) => onUserCommands?.(next)} /> });
  pages.push({ id: "model", title: "Model trên máy", icon: "app", body: <ModelPage ipc={ipc} /> });
  pages.push(
    {
      id: "system",
      title: "Hệ thống",
      icon: "app",
      alert: viewers.length > 0 || !!ai?.broken,
      body: (
        <>
          {explorer && (
            <Group title="Trình duyệt file mặc định">
              <Line
                title={explorer.on ? "Đang dùng app này" : "Chưa dùng app này"}
                note={explorer.on ? "Thư mục, ổ đĩa và Win E đang mở bằng app này." : "Thư mục, ổ đĩa và Win E chưa mở hết bằng app này."}
              >
                <button type="button" className="secondary" disabled={explorer.busy} onClick={() => void explorer.change(!explorer.on)}>
                  {explorer.on ? "Trả lại cho File Explorer" : "Đặt app này làm mặc định"}
                </button>
              </Line>
              {explorer.error && (
                <p className="warn" role="alert">
                  {explorer.error}
                </p>
              )}
            </Group>
          )}
          {viewers.length > 0 && (
            <Group title={`${viewers.length} trình xem lỗi`}>
              <ul>
                {viewers.map((p) => (
                  <li key={p.file}>{`${p.file}: ${p.issues.map((i) => `${i.path} ${i.message}`.trim()).join("; ")}`}</li>
                ))}
              </ul>
            </Group>
          )}
          {ai?.broken && (
            <Group title="File cài đặt hỏng">
              <p>Một file cài đặt hỏng đã được giữ lại ở {ai.broken}</p>
            </Group>
          )}
          {!explorer && !viewers.length && !ai?.broken && <p className="mute">Không có gì cần chỉnh.</p>}
        </>
      ),
    },
    {
      id: "ai",
      title: "AI",
      icon: "cloud",
      body: ai && (
        <>
          <Group title="Quyền đọc">
            <Switch
              title="Cho AI đọc các thư mục dưới đây"
              note="Nếu AI bạn dùng chạy trên đám mây, nội dung file nó đọc sẽ rời khỏi máy này."
              checked={ai.enabled}
              onChange={(on) => change(ipc.setAiEnabled(on))}
            />
          </Group>
          <Group title="Thư mục AI được đọc">
            {ai.enabled && ai.roots.length === 0 && <p className="warn">Chọn ít nhất một thư mục.</p>}
            {ai.roots.length > 0 && (
              <ul>
                {ai.roots.map((root) => (
                  <li key={root} className="set-line">
                    <span>{root}</span>
                    <button type="button" className="secondary" aria-label={`Bỏ ${root}`} onClick={() => change(ipc.removeAiRoot(root))}>
                      Bỏ
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <form
              onSubmit={(e) => {
                e.preventDefault();
                change(ipc.addAiRoot(typed.trim()));
                setTyped("");
              }}
            >
              <input aria-label="Thư mục khác" placeholder="D:\Thư mục khác" value={typed} onChange={(e) => setTyped(e.target.value)} />
              <button type="submit" className="secondary" disabled={!typed.trim()}>
                Thêm
              </button>
              {/* Home, Thùng rác... là trang ảo, không phải thư mục. */}
              <button type="button" className="secondary" disabled={currentFolder.startsWith("sfe:")} onClick={() => change(ipc.addAiRoot(currentFolder))}>
                Thêm thư mục đang mở
              </button>
            </form>
            {problem && (
              <p className="warn" role="alert">
                {problem}
              </p>
            )}
          </Group>
          <Group title="Kết nối">
            <Line title="Cấu hình MCP" note="Dán vào phần cài đặt MCP của ứng dụng AI.">
              {copied === "ok" && <span role="status">Đã chép.</span>}
              <button
                type="button"
                className="primary"
                onClick={() => void navigator.clipboard.writeText(config()).then(() => setCopied("ok"), () => setCopied("failed"))}
              >
                Chép cấu hình MCP
              </button>
            </Line>
            {copied === "failed" && (
              <>
                <p className="warn">Không chép được. Hãy chọn và chép đoạn dưới đây.</p>
                <textarea aria-label="Cấu hình MCP" readOnly rows={8} value={config()} />
              </>
            )}
          </Group>
        </>
      ),
    },
  );

  const tabKeys = (e: KeyboardEvent<HTMLElement>) => {
    const now = pages.findIndex((p) => p.id === shown);
    const to =
      e.key === "ArrowDown" || e.key === "ArrowRight" ? now + 1
      : e.key === "ArrowUp" || e.key === "ArrowLeft" ? now - 1
      : e.key === "Home" ? 0
      : e.key === "End" ? pages.length - 1
      : undefined;
    if (to === undefined) return;
    e.preventDefault();
    const next = (to + pages.length) % pages.length;
    setShown(pages[next].id);
    e.currentTarget.querySelectorAll<HTMLElement>("[role=tab]")[next].focus();
  };
  /** Tab ở mép thì vòng lại, để con trỏ không rơi ra phía sau. */
  const keepInside = (e: KeyboardEvent<HTMLElement>) => {
    if (e.key !== "Tab" || e.ctrlKey) return;
    const stops = [...e.currentTarget.querySelectorAll<HTMLElement>("button, input, textarea, summary")].filter(
      (s) => !s.matches(":disabled, [tabindex='-1'], [type=radio]:not(:checked)") && !s.closest("[hidden]"),
    );
    const [first, last] = [stops[0], stops[stops.length - 1]];
    const inside = e.currentTarget.contains(document.activeElement) && document.activeElement !== e.currentTarget;
    if (inside && document.activeElement !== (e.shiftKey ? first : last)) return;
    e.preventDefault();
    (e.shiftKey ? last : first).focus();
  };

  return (
    <div className="settings" hidden={!open} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={box} role="dialog" aria-modal="true" aria-label="Cài đặt" hidden={!open} tabIndex={-1} onKeyDown={keepInside}>
        <nav>
          <h2>Cài đặt</h2>
          <div role="tablist" aria-label="Mục cài đặt" aria-orientation="vertical" onKeyDown={tabKeys}>
            {pages.map(({ id, title, icon, alert }) => (
              <button
                key={id}
                type="button"
                role="tab"
                id={`set-tab-${id}`}
                aria-controls={`set-${id}`}
                aria-selected={id === shown}
                aria-label={alert ? `${title}, có lỗi cần xem` : undefined}
                tabIndex={id === shown ? 0 : -1}
                onClick={() => setShown(id)}
              >
                <Icon name={icon} />
                <span>{title}</span>
                {alert && <i className="set-alert" />}
              </button>
            ))}
          </div>
        </nav>
        <div className="set-main">
          <header>
            <h3>{pages.find((p) => p.id === shown)?.title}</h3>
            <button type="button" className="set-close" aria-label="Đóng" onClick={onClose}>
              <Icon name="close" />
            </button>
          </header>
          {pages.map(({ id, body }) => (
            <div key={id} className="set-page" role="tabpanel" id={`set-${id}`} aria-labelledby={`set-tab-${id}`} hidden={id !== shown}>
              {body}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
