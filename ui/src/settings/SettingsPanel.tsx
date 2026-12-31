import { IndexPage } from "./IndexPage";
import { ModelPage } from "./ModelPage";
import { RulesPage } from "./RulesPage";
import { ShortcutsPage } from "./ShortcutsPage";
import { CommandsPage } from "./CommandsPage";
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { chosenLang, type Lang, LANGS, setLang, systemLang, t, tm } from "../i18n";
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
  /** Currently viewed folder, for quickly adding to the allowed AI folders list. */
  currentFolder: string;
  onClose(): void;
  onTheme?(theme: Theme): void;
  userCommands?: UserCommand[];
  onUserCommands?(commands: UserCommand[]): void;
  onRules?(): void;
  explorer?: DefaultExplorer;
  prefs?: Prefs;
  onPrefs?(prefs: Prefs): void;
}

interface Page {
  id: string;
  title: string;
  icon: IconName;
  /** This page has errors that need attention. */
  alert?: boolean;
  body: ReactNode;
}

/** Always mounted (only hidden), because the theme picker inside applies the theme on startup. */
export function SettingsPanel({ ipc, open, currentFolder, onClose, onTheme, explorer, prefs, onPrefs, userCommands = [], onUserCommands, onRules }: Props) {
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

  // Focus enters the dialog on open and returns to the previous element on close.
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
    JSON.stringify({ mcpServers: { "savvyfolder": { command: ai?.mcpCommand, args: ["mcp"] } } }, null, 2);

  const pages: Page[] = [
    {
      id: "look",
      title: t("Giao diện"),
      icon: "palette",
      body: (
        <>
          <ThemePicker ipc={ipc} onTheme={onTheme} />
          <Group title={t("Ngôn ngữ")}>
            <Line title={t("Ngôn ngữ giao diện")} note={t("Đổi ngôn ngữ sẽ tải lại cửa sổ.")}>
              <select aria-label={t("Ngôn ngữ")} value={chosenLang} onChange={(e) => setLang(e.target.value as Lang | "system")}>
                <option value="system">{t("Theo Windows ({0})", LANGS.find(([code]) => code === systemLang)![1])}</option>
                {LANGS.map(([code, label]) => (
                  <option key={code} value={code} lang={code}>
                    {label}
                  </option>
                ))}
              </select>
            </Line>
          </Group>
        </>
      ),
    },
  ];
  if (prefs) {
    const toggle = (key: "hideExt" | "showSystem" | "checkboxes" | "details", title: string, note?: string) => (
      <Switch title={title} note={note} checked={prefs[key]} onChange={(on) => onPrefs?.({ ...prefs, [key]: on })} />
    );
    pages.push(
      {
        id: "view",
        title: t("Hiển thị"),
        icon: "eye",
        body: (
          <>
            <Group title={t("Danh sách file")}>
              {toggle("hideExt", t("Ẩn đuôi file"))}
              {toggle("showSystem", t("Hiện file hệ thống"), t("Cần bật cả Hiện file ẩn."))}
              {toggle("checkboxes", t("Ô đánh dấu để chọn"))}
            </Group>
            <Group title={t("Bố cục")}>{toggle("details", t("Khung chi tiết bên phải"), t("Bật, tắt nhanh bằng Alt Shift P."))}</Group>
          </>
        ),
      },
      {
        id: "menu",
        title: t("Menu chuột phải"),
        icon: "list",
        body: <MenuSettings hidden={prefs.menuHidden} onChange={(menuHidden) => onPrefs?.({ ...prefs, menuHidden })} />,
      },
    );
  }
  if (prefs) pages.push({ id: "keys", title: t("Phím tắt"), icon: "keyboard", body: <ShortcutsPage keys={prefs.keys ?? {}} onChange={(keys) => onPrefs?.({ ...prefs, keys })} /> });
  pages.push({ id: "commands", title: t("Lệnh tự đặt"), icon: "terminal", body: <CommandsPage ipc={ipc} commands={userCommands} onChange={(next) => onUserCommands?.(next)} /> });
  pages.push({ id: "rules", title: t("Luật sắp xếp"), icon: "funnel", body: <RulesPage ipc={ipc} currentFolder={currentFolder} open={open && shown === "rules"} onChange={() => onRules?.()} /> });
  pages.push({ id: "model", title: t("Model trên máy"), icon: "chip", body: <ModelPage ipc={ipc} /> });
  pages.push({ id: "index", title: t("Chỉ mục"), icon: "database", body: <IndexPage ipc={ipc} currentFolder={currentFolder} open={open && shown === "index"} /> });
  pages.push(
    {
      id: "system",
      title: t("Hệ thống"),
      icon: "monitor",
      alert: viewers.length > 0 || !!ai?.broken,
      body: (
        <>
          {explorer && (
            <Group title={t("Trình duyệt file mặc định")}>
              <Line
                title={t(explorer.on ? "Đang dùng app này" : "Chưa dùng app này")}
                note={t(explorer.on ? "Thư mục, ổ đĩa và Win E đang mở bằng app này." : "Thư mục, ổ đĩa và Win E chưa mở hết bằng app này.")}
              >
                <button type="button" className="secondary" disabled={explorer.busy} onClick={() => void explorer.change(!explorer.on)}>
                  {t(explorer.on ? "Trả lại cho File Explorer" : "Đặt app này làm mặc định")}
                </button>
              </Line>
              {explorer.error && (
                <p className="warn" role="alert">
                  {tm(explorer.error)}
                </p>
              )}
            </Group>
          )}
          {prefs && (
            <Group title="SavvyFolder">
              <Switch
                title={t("Báo khi có bản mới")}
                note={t("Mỗi ngày hỏi savvyfolder.com một lần. Không gửi thông tin về bạn hay file của bạn.")}
                checked={!!prefs.updates}
                onChange={(updates) => onPrefs?.({ ...prefs, updates })}
              />
            </Group>
          )}
          {viewers.length > 0 && (
            <Group title={t("{0} trình xem lỗi", viewers.length)}>
              <ul>
                {viewers.map((p) => (
                  <li key={p.file}>{`${p.file}: ${p.issues.map((i) => `${i.path} ${tm(i.message)}`.trim()).join("; ")}`}</li>
                ))}
              </ul>
            </Group>
          )}
          {ai?.broken && (
            <Group title={t("File cài đặt hỏng")}>
              <p>{t("Một file cài đặt hỏng đã được giữ lại ở {0}", ai.broken)}</p>
            </Group>
          )}
          {!explorer && !prefs && !viewers.length && !ai?.broken && <p className="mute">{t("Không có gì cần chỉnh.")}</p>}
        </>
      ),
    },
    {
      id: "ai",
      title: "AI",
      icon: "sparkle",
      body: ai && (
        <>
          <Group title={t("Quyền đọc")}>
            <Switch
              title={t("Cho AI đọc các thư mục dưới đây")}
              note={t("Nếu AI bạn dùng chạy trên đám mây, nội dung file nó đọc sẽ rời khỏi máy này.")}
              checked={ai.enabled}
              onChange={(on) => change(ipc.setAiEnabled(on))}
            />
          </Group>
          <Group title={t("Thư mục AI được đọc")}>
            {ai.enabled && ai.roots.length === 0 && <p className="warn">{t("Chọn ít nhất một thư mục.")}</p>}
            {ai.roots.length > 0 && (
              <ul>
                {ai.roots.map((root) => (
                  <li key={root} className="set-line">
                    <span>{root}</span>
                    <button type="button" className="secondary" aria-label={t("Bỏ {0}", root)} onClick={() => change(ipc.removeAiRoot(root))}>
                      {t("Bỏ")}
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
              <input aria-label={t("Thư mục khác")} placeholder={t("D:\\Thư mục khác")} value={typed} onChange={(e) => setTyped(e.target.value)} />
              <button type="submit" className="secondary" disabled={!typed.trim()}>
                {t("Thêm")}
              </button>
              {/* Home, Recycle Bin, etc. are virtual pages, not folders. */}
              <button type="button" className="secondary" disabled={currentFolder.startsWith("sfe:")} onClick={() => change(ipc.addAiRoot(currentFolder))}>
                {t("Thêm thư mục đang mở")}
              </button>
            </form>
            {problem && (
              <p className="warn" role="alert">
                {tm(problem)}
              </p>
            )}
          </Group>
          <Group title={t("Kết nối")}>
            <Line title={t("Cấu hình MCP")} note={t("Dán vào phần cài đặt MCP của ứng dụng AI.")}>
              {copied === "ok" && <span role="status">{t("Đã chép.")}</span>}
              <button
                type="button"
                className="primary"
                onClick={() => void navigator.clipboard.writeText(config()).then(() => setCopied("ok"), () => setCopied("failed"))}
              >
                {t("Chép cấu hình MCP")}
              </button>
            </Line>
            {copied === "failed" && (
              <>
                <p className="warn">{t("Không chép được. Hãy chọn và chép đoạn dưới đây.")}</p>
                <textarea aria-label={t("Cấu hình MCP")} readOnly rows={8} value={config()} />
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
  /** Wrap Tab at the edges so focus doesn't escape behind the dialog. */
  const keepInside = (e: KeyboardEvent<HTMLElement>) => {
    if (e.key !== "Tab" || e.ctrlKey) return;
    const stops = [...e.currentTarget.querySelectorAll<HTMLElement>("button, input, select, textarea, summary")].filter(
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
      <div ref={box} role="dialog" aria-modal="true" aria-label={t("Cài đặt")} hidden={!open} tabIndex={-1} onKeyDown={keepInside}>
        <nav>
          <h2>{t("Cài đặt")}</h2>
          <div role="tablist" aria-label={t("Mục cài đặt")} aria-orientation="vertical" onKeyDown={tabKeys}>
            {pages.map(({ id, title, icon, alert }) => (
              <button
                key={id}
                type="button"
                role="tab"
                id={`set-tab-${id}`}
                aria-controls={`set-${id}`}
                aria-selected={id === shown}
                aria-label={alert ? t("{0}, có lỗi cần xem", title) : undefined}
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
            <button type="button" className="set-close" aria-label={t("Đóng")} onClick={onClose}>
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
