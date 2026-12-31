import { type KeyboardEvent, type MouseEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { msg, t } from "../i18n";
import { Icon, type IconName } from "../Icon";
import type { HomeFile, HomeFiles, Ipc, Places, SfeError } from "../ipc";
import { copyPathText } from "../lib/clipboard";
import { readStored, texts, writeStored } from "../lib/store";
import { formatClock, formatDate, formatSize } from "../listing/format";
import { iconOf } from "../listing/kinds";
import { FileThumb } from "../listing/thumbs";
import { type Entry, Menu, type Point } from "../menu/Menu";
import { nameOf, parentOf, samePath } from "../nav/path";
import { FOLDER_ICONS } from "../nav/Sidebar";
import { forgetVisit, forgetVisits, visited } from "../nav/visited";
import { dayTitle } from "./days";

interface Props {
  ipc: Ipc;
  /** Reload when this changes. */
  reload: number;
  pins: number;
  /** Changing this moves focus to the filter box. */
  filterRequest: number;
  onGo(path: string): void;
  onNewTab(path: string): void;
  onNewWindow(path: string): void;
  onMap(path: string): void;
  onReveal(folder: string, name: string): void;
  onPinned(): void;
  onDuplicates(path: string): void;
  onFreeSpace(drive: string): void;
  onApps(): void;
  onPerformance(): void;
  onError(message: string): void;
}

/** Titles of collapsed sections, persisted across sessions. */
const CLOSED = "sfe.home";
const FOLDERS_SHOWN = 8;
const FILES_SHOWN = 20;
/** Drives at or above this usage level are highlighted with color. */
const NEARLY_FULL = 0.9;

const KINDS: [string, IconName[]][] = [
  [msg("Tài liệu"), ["doc", "sheet"]],
  [msg("Ảnh"), ["image"]],
  [msg("Video"), ["video"]],
  [msg("Nhạc"), ["audio"]],
];

const extOf = (name: string) => (/.\.([^.]+)$/.exec(name)?.[1] ?? "").toLowerCase();
const iconFor = (file: HomeFile) => iconOf({ kind: "file", ext: extOf(file.name) });
/** Lowercase without accents, so "tai lieu" finds "Tài liệu". */
const plain = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/đ/g, "d");

/** Starting view: drives, frequent and recent folders, Favorites, and recently opened files. */
export function Home({ ipc, reload, pins, filterRequest, onGo, onNewTab, onNewWindow, onMap, onReveal, onPinned, onDuplicates, onFreeSpace, onApps, onPerformance, onError }: Props) {
  const [places, setPlaces] = useState<Places>();
  const [files, setFiles] = useState<HomeFiles>();
  const [folders, setFolders] = useState<string[]>([]);
  const [menu, setMenu] = useState<{ at: Point; name: string; entries: Entry[] }>();
  const [changed, setChanged] = useState(0);
  const [filter, setFilter] = useState("");
  const [kind, setKind] = useState<string>();
  const [all, setAll] = useState(false);
  const [closed, setClosed] = useState(() => texts(readStored(CLOSED)));
  const page = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLInputElement>(null);
  const failed = (e: SfeError) => onError(e.message);
  const again = () => setChanged((n) => n + 1);

  useEffect(() => {
    let gone = false;
    const load = () => {
      ipc.places().then((p) => !gone && setPlaces(p), failed);
      ipc.home().then((f) => !gone && setFiles(f), failed);
      const been = visited();
      ipc.missingDirs(been).then((missing) => !gone && setFolders(been.filter((p) => !missing.includes(p))), failed);
    };
    load();
    // Returning after opening a file in another app: the Recent list has changed.
    window.addEventListener("focus", load);
    return () => {
      gone = true;
      window.removeEventListener("focus", load);
    };
  }, [ipc, reload, pins, changed]);

  const asked = useRef(filterRequest);
  useEffect(() => {
    if (asked.current === filterRequest) return;
    asked.current = filterRequest;
    box.current?.focus();
    box.current?.select();
  }, [filterRequest]);

  const wanted = plain(filter.trim());
  const matches = (...names: string[]) => !wanted || names.some((name) => plain(name).includes(wanted));

  const quick = [
    ...(places?.folders ?? []).map((f) => ({ path: f.path, label: t(f.name), icon: FOLDER_ICONS[f.kind] ?? "folder" })),
    ...(places?.pinned ?? []).map((f) => ({ path: f.path, label: f.name, icon: "folder" as const })),
  ];
  const drives = (places?.drives ?? []).map((d) => ({ ...d, label: d.path.replace(/\\$/, "") })).filter((d) => matches(d.label));
  const shownQuick = quick.filter((f) => matches(f.label));
  const recentFolders = folders
    .filter((path) => !quick.some((f) => samePath(f.path, path)))
    .map((path) => ({ path, label: nameOf(path) }))
    .filter((f) => matches(f.label))
    .slice(0, FOLDERS_SHOWN);
  const favorites = (files?.favorites ?? []).filter((f) => matches(f.name));
  const kinds = KINDS.filter(([, icons]) => files?.recent.some((f) => icons.includes(iconFor(f))));
  // The chosen type may be gone after a reload: show everything then.
  const icons = kinds.find(([name]) => name === kind)?.[1];
  const recent = (files?.recent ?? []).filter((f) => matches(f.name) && (!icons || icons.includes(iconFor(f))));
  const shownRecent = all || wanted ? recent : recent.slice(0, FILES_SHOWN);
  const nothing = !!wanted && !!places && !!files && !drives.length && !shownQuick.length && !recentFolders.length && !favorites.length && !recent.length;

  const openMenu = (e: MouseEvent, name: string, entries: Entry[]) => {
    e.preventDefault();
    setMenu({ at: { x: e.clientX, y: e.clientY }, name, entries });
  };
  const copyPath = (path: string): Entry => ({
    label: t("Chép đường dẫn"),
    icon: "copy",
    run: () => void copyPathText([path]).catch(() => onError(t("Không chép được đường dẫn."))),
  });

  const open = (file: HomeFile) => void ipc.openPath(file.path).catch(failed);
  const fileEntries = (file: HomeFile): Entry[] => {
    const liked = files?.favorites.some((f) => samePath(f.path, file.path));
    return [
      { label: t("Mở"), icon: "open", keys: "Enter", run: () => open(file) },
      { label: t("Mở thư mục chứa"), icon: "folder", run: () => onReveal(file.folder, file.name) },
      copyPath(file.path),
      "-",
      { label: t(liked ? "Bỏ khỏi Yêu thích" : "Thêm vào Yêu thích"), icon: "star", run: () => void (liked ? ipc.unfavorite(file.path) : ipc.favorite(file.path)).then(again, failed) },
      ...(file.openedMs === null ? [] : [{ label: t("Bỏ khỏi Gần đây"), icon: "close", run: () => void ipc.forgetRecent(file.path).then(again, failed) } as const]),
    ];
  };
  const folderEntries = (path: string, from: "quick" | "recent" | "drive"): Entry[] => {
    const pinned = places?.pinned.some((p) => samePath(p.path, path));
    return [
      { label: t("Mở trong tab mới"), icon: "tab", run: () => onNewTab(path) },
      { label: t("Mở trong cửa sổ mới"), icon: "window", run: () => onNewWindow(path) },
      copyPath(path),
      "-",
      { label: t("Bản đồ dung lượng"), icon: "map", run: () => onMap(path) },
      { label: t("Tìm file trùng…"), icon: "duplicate", run: () => onDuplicates(path) },
      ...(from === "drive" ? [{ label: t("Giải phóng dung lượng…"), icon: "clean" as const, run: () => onFreeSpace(path) }] : []),
      ...(from === "drive" || (from === "quick" && !pinned)
        ? []
        : (["-", { label: t(pinned ? "Bỏ ghim" : "Ghim vào cột trái"), icon: pinned ? "unpin" : "pin", run: () => void (pinned ? ipc.unpin(path) : ipc.pin(path)).then(onPinned, failed) }] as Entry[])),
      ...(from === "recent" ? [{ label: t("Bỏ khỏi Gần đây"), icon: "close", run: () => (forgetVisit(path), again()) } as const] : []),
    ];
  };
  /** Shared props for every folder and drive: open, middle-click open, context menu, file drop. */
  const place = (path: string, label: string, from: "quick" | "recent" | "drive") => ({
    type: "button" as const,
    title: path,
    "data-drop": path,
    onClick: () => onGo(path),
    onMouseDown: (e: MouseEvent) => e.button === 1 && e.preventDefault(),
    onAuxClick: (e: MouseEvent) => e.button === 1 && onNewTab(path),
    onContextMenu: (e: MouseEvent) => openMenu(e, label, folderEntries(path, from)),
  });

  const rows = (items: HomeFile[], time: (ms: number) => string = formatDate) => (
    <div className="files">
      {items.map((file) => (
        <button
          key={file.path}
          type="button"
          title={file.path}
          onDoubleClick={() => open(file)}
          // `detail` is 0 for keyboard activation.
          onClick={(e) => e.detail === 0 && open(file)}
          onContextMenu={(e) => openMenu(e, file.name, fileEntries(file))}
        >
          <FileThumb ipc={ipc} path={file.path} ext={extOf(file.name)} stamp={file.openedMs} fallback={iconFor(file)} />
          <span>{file.name}</span>
          <small>{file.folder}</small>
          {file.openedMs !== null && <time dateTime={new Date(file.openedMs).toISOString()}>{time(file.openedMs)}</time>}
        </button>
      ))}
    </div>
  );
  /** Recent files, newest first, under one title per day. */
  const byDay = () => {
    const now = Date.now();
    const days = new Map<string, HomeFile[]>();
    for (const file of shownRecent) {
      const title = dayTitle(file.openedMs ?? 0, now);
      days.set(title, [...(days.get(title) ?? []), file]);
    }
    return [...days].map(([title, items]) => (
      <div key={title} role="group" aria-label={t(title)}>
        <h4>{t(title)}</h4>
        {rows(items, title === msg("Hôm nay") || title === msg("Hôm qua") ? formatClock : formatDate)}
      </div>
    ));
  };

  const toggle = (title: string) => {
    const next = closed.includes(title) ? closed.filter((c) => c !== title) : [...closed, title];
    setClosed(next);
    writeStored(CLOSED, next);
  };
  /** A section with a clickable title. While filtering, collapsed sections open and empty ones hide. */
  const section = (title: string, count: number, body: ReactNode, extra?: ReactNode) => {
    if (wanted && !count) return null;
    const shown = !!wanted || !closed.includes(title);
    return (
      <section>
        <header>
          <h3>
            <button type="button" aria-expanded={shown} disabled={!!wanted} onClick={() => toggle(title)}>
              <Icon name="right" />
              {t(title)}
            </button>
          </h3>
          {shown && extra}
        </header>
        {shown && body}
      </section>
    );
  };

  /** Up and down arrows walk through the files, starting from the filter box. */
  const walk = (e: KeyboardEvent) => {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step || e.ctrlKey || e.altKey || e.shiftKey || menu) return;
    const list = [...(page.current?.querySelectorAll<HTMLElement>(".files button") ?? [])];
    const now = list.indexOf(e.target as HTMLElement);
    if (now < 0 && (e.target !== box.current || step < 0)) return;
    e.preventDefault();
    (list[now + step] ?? (now + step < 0 ? box.current : undefined))?.focus();
  };

  return (
    <div className="home" ref={page} onKeyDown={walk}>
      <div className="home-top">
        <label className="filter">
          <Icon name="search" />
          <input
            ref={box}
            type="search"
            aria-label={t("Lọc theo tên")}
            placeholder={t("Lọc theo tên (Ctrl F)")}
            value={filter}
            spellCheck={false}
            onChange={(e) => setFilter(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Escape") return;
              setFilter("");
              e.currentTarget.blur();
            }}
          />
        </label>
        <button type="button" className="secondary" onClick={() => onFreeSpace("C:\\")}>
          {t("Giải phóng dung lượng…")}
        </button>
        <button type="button" className="secondary" onClick={onApps}>
          {t("Gỡ ứng dụng…")}
        </button>
        <button type="button" className="secondary" onClick={onPerformance}>
          {t("Tối ưu hiệu năng…")}
        </button>
      </div>
      {nothing && <p>{t("Không có mục nào khớp “{0}”", filter.trim())}</p>}
      {section(
        msg("Thường dùng"),
        shownQuick.length,
        <div className="tiles">
          {shownQuick.map((f) => (
            <button key={f.path} {...place(f.path, f.label, "quick")}>
              <Icon name={f.icon} />
              {f.label}
            </button>
          ))}
        </div>,
      )}
      {drives.length > 0 &&
        section(
          msg("Ổ đĩa"),
          drives.length,
          <div className="tiles drives">
            {drives.map((d) => {
              const used = d.free !== null && d.total ? 1 - d.free / d.total : undefined;
              return (
                <button key={d.path} className="drive" {...place(d.path, d.label, "drive")}>
                  <Icon name="drive" />
                  <span>
                    <span className="drive-name">
                      <bdi>{d.label}</bdi>
                      {d.free !== null && <small>{t("{0} trống", formatSize(d.free))}</small>}
                    </span>
                    {used !== undefined && (
                      <span className={used >= NEARLY_FULL ? "meter full" : "meter"} aria-hidden="true">
                        <span style={{ width: `${Math.round(used * 100)}%` }} />
                      </span>
                    )}
                  </span>
                </button>
              );
            })}
          </div>,
        )}
      {recentFolders.length > 0 &&
        section(
          msg("Thư mục gần đây"),
          recentFolders.length,
          <div className="tiles wide">
            {recentFolders.map((f) => (
              <button key={f.path} {...place(f.path, f.label, "recent")}>
                <Icon name="folder" />
                <span>
                  <span>{f.label}</span>
                  <small>{parentOf(f.path)}</small>
                </span>
              </button>
            ))}
          </div>,
          <button type="button" className="chip" onClick={() => (forgetVisits(), again())}>
            {t("Bỏ hết")}
          </button>,
        )}
      {section(
        msg("Yêu thích"),
        favorites.length,
        files && (favorites.length ? rows(favorites) : <p>{t("Chưa có. Bấm phải vào một file rồi chọn “Thêm vào Yêu thích”.")}</p>),
      )}
      {section(
        msg("Gần đây"),
        recent.length,
        files && (
          <>
            {recent.length ? byDay() : <p>{t("Chưa có file nào mở gần đây.")}</p>}
            {shownRecent.length < recent.length && (
              <button type="button" className="secondary" onClick={() => setAll(true)}>
                {t("Xem thêm")}
              </button>
            )}
          </>
        ),
        kinds.length > 0 && (
          <div className="chips" role="group" aria-label={t("Loại")}>
            {[undefined, ...kinds.map(([name]) => name)].map((name) => (
              <button key={name ?? ""} type="button" className="chip" aria-pressed={name === (icons && kind)} onClick={() => setKind(name)}>
                {t(name ?? "Tất cả")}
              </button>
            ))}
          </div>
        ),
      )}
      {menu && <Menu at={menu.at} label={t("Lệnh cho {0}", menu.name)} entries={menu.entries} onClose={() => setMenu(undefined)} />}
    </div>
  );
}
