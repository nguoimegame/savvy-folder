import { useEffect, useState, type MouseEvent, type ReactNode } from "react";
import { lang, msg, t } from "../i18n";
import { Icon, type IconName } from "../Icon";
import type { Folder, Ipc, Places, SfeError, ShellEntry } from "../ipc";
import { useWindowEvent } from "../lib/hooks";
import { readStored, texts, writeStored } from "../lib/store";
import { formatSize } from "../listing/format";
import { type Entry, Menu, type Point } from "../menu/Menu";
import { PromptDialog } from "../ops/ConfirmDialog";
import { BIN, devicePath, GALLERY, GALLERY_LABEL, HOME, HOME_LABEL, NET, samePath, WEBSITES } from "./path";
import { Tree } from "./Tree";

/** Icons of the known folders, also used on Home. */
export const FOLDER_ICONS: Record<Folder["kind"], IconName> = { downloads: "folder", documents: "doc", desktop: "app", pictures: "image", music: "audio", videos: "video", onedrive: "folder", cloud: "folder", home: "folder" };

/** Drives at or above this usage level are highlighted with color. */
const NEARLY_FULL = 0.9;

/** Names of collapsed groups, persisted across sessions. */
const CLOSED = "sfe.side";

interface Props {
  ipc: Ipc;
  path: string;
  showHidden: boolean;
  /** Reloads the pinned list whenever this changes. */
  pins: number;
  onGo(path: string): void;
  onNewTab(path: string): void;
  onNewWindow(path: string): void;
  onPinned(): void;
  onFreeSpace(drive: string): void;
  onApps(): void;
  onPerformance(): void;
  onError(message: string): void;
}

export function Sidebar({ ipc, path, showHidden, pins, onGo, onNewTab, onNewWindow, onPinned, onFreeSpace, onApps, onPerformance, onError }: Props) {
  const [places, setPlaces] = useState<Places>({ folders: [], pinned: [], drives: [], wsl: [] });
  const [menu, setMenu] = useState<{ at: Point; path: string; pinned: boolean }>();
  const [renaming, setRenaming] = useState<string>();
  const [changes, setChanges] = useState(0);
  const [closed, setClosed] = useState(() => texts(readStored(CLOSED)));

  // Reload on window focus: a USB may have been plugged in, sizes changed, or another window pinned
  // an item.
  const load = () => void ipc.places().then(setPlaces, () => {});
  useEffect(load, [ipc, pins, changes]);
  useWindowEvent("focus", load);
  // Phones have no drive letter: query at startup and on every window focus.
  const [devices, setDevices] = useState<ShellEntry[]>([]);
  const find = () => void ipc.devices().then(setDevices, () => {});
  useEffect(find, [ipc]);
  useWindowEvent("focus", find);

  // Drive plugged or unplugged while open: poll drive letters (cheap) and reload sidebar only on
  // change.
  useEffect(() => {
    let known: number | undefined;
    const timer = setInterval(() => {
      void ipc.driveMask().then(
        (mask) => {
          if (known !== undefined && mask !== known) setChanges((n) => n + 1);
          known = mask;
        },
        () => {},
      );
    }, 2000);
    return () => clearInterval(timer);
  }, [ipc]);

  /** Shared props for every item: open, middle-click open, context menu. */
  const place = (at: string, pinned = false) => ({
    type: "button" as const,
    "aria-current": samePath(at, path) ? ("page" as const) : undefined,
    "data-drop": at.startsWith("sfe:") ? undefined : at,
    onClick: () => onGo(at),
    onMouseDown: (e: MouseEvent) => e.button === 1 && e.preventDefault(),
    onAuxClick: (e: MouseEvent) => e.button === 1 && onNewTab(at),
    onContextMenu: (e: MouseEvent) => {
      e.preventDefault();
      setMenu({ at: { x: e.clientX, y: e.clientY }, path: at, pinned });
    },
  });
  const fail = (e: SfeError) => onError(e.message);
  /** Drag a pinned item onto another pinned item to reorder. */
  const hold = (e: MouseEvent, path: string) => {
    if (e.button !== 0) return;
    const drop = (up: globalThis.MouseEvent) => {
      window.removeEventListener("mouseup", drop);
      const before = (up.target as Element).closest?.<HTMLElement>("[data-pin]")?.dataset.pin;
      if (before && before !== path) void ipc.movePin(path, before).then(() => setChanges((n) => n + 1), fail);
    };
    window.addEventListener("mouseup", drop);
  };
  /** Drive-specific commands. */
  const driveEntries = (at: string): Entry[] => {
    const drive = places.drives.find((d) => d.path === at);
    if (!drive) return [];
    return [
      "-",
      ...(drive.removable ? [{ label: t("Đẩy ổ ra"), icon: "eject" as const, run: () => void ipc.driveCommand(at, "Eject").then(() => setChanges((n) => n + 1), fail) }] : []),
      { label: t("Giải phóng dung lượng…"), icon: "clean", run: () => onFreeSpace(at) },
      { label: t("Gỡ ứng dụng…"), icon: "uninstall", run: onApps },
      { label: t("Tối ưu hiệu năng…"), icon: "speed", run: onPerformance },
      { label: t("Đổi tên ổ…"), icon: "rename", run: () => setRenaming(at) },
      // Windows does not allow formatting the system drive.
      ...(at.toUpperCase() === "C:\\" ? [] : [{ label: t("Format…"), icon: "eraser" as const, run: () => void ipc.driveCommand(at, "Format").catch(fail) }]),
    ];
  };
  const entries = ({ path: at, pinned }: { path: string; pinned: boolean }): Entry[] => [
    { label: t("Mở trong tab mới"), icon: "tab", run: () => onNewTab(at) },
    { label: t("Mở trong cửa sổ mới"), icon: "window", run: () => onNewWindow(at) },
    ...driveEntries(at),
    ...(pinned
      ? (["-", { label: t("Bỏ ghim"), icon: "unpin", run: () => void ipc.unpin(at).then(onPinned, (e: SfeError) => onError(e.message)) }] as Entry[])
      : []),
  ];

  /** A sidebar item along with the folder tree beneath it. */
  const branch = (at: string, name: string, row: ReactNode) => (
    <Tree key={at} ipc={ipc} path={at} name={name} showHidden={showHidden} item={place}>
      {row}
    </Tree>
  );

  const toggle = (title: string) => {
    const next = closed.includes(title) ? closed.filter((t) => t !== title) : [...closed, title];
    setClosed(next);
    writeStored(CLOSED, next);
  };
  /** A group with a clickable header to collapse it; empty groups are hidden. */
  const group = (title: string, rows: ReactNode[]) => {
    if (!rows.length) return null;
    const open = !closed.includes(title);
    return (
      <>
        <h2>
          <button type="button" aria-expanded={open} onClick={() => toggle(title)}>
            <Icon name="right" />
            {/* Group name is plural, distinct from the "Folder" type in the list. */}
            {lang !== "vi" && title === msg("Thư mục") ? t("Các thư mục") : t(title)}
          </button>
        </h2>
        {open && rows}
      </>
    );
  };

  return (
    <nav className="side" aria-label={t("Vị trí")} data-pin-here="">
      <button className="place root" {...place(HOME)}>
        <Icon name="home" />
        <span>{HOME_LABEL}</span>
      </button>
      <button className="place root" {...place(GALLERY)}>
        <Icon name="image" />
        <span>{GALLERY_LABEL}</span>
      </button>
      {group(
        msg("Thư mục"),
        places.folders.map((f) => {
          const label = t(f.name);
          return branch(
            f.path,
            label,
            <button className="place" {...place(f.path)}>
              <Icon name={FOLDER_ICONS[f.kind] ?? "folder"} />
              <span>{label}</span>
            </button>,
          );
        }),
      )}
      {group(
        msg("Đã ghim"),
        places.pinned.map((p) =>
          branch(
            p.path,
            p.name,
            <button className="place" title={p.path} {...place(p.path, true)} data-pin={p.path} onMouseDown={(e) => (e.button === 1 ? e.preventDefault() : hold(e, p.path))}>
              <Icon name="folder" />
              <span>{p.name}</span>
            </button>,
          ),
        ),
      )}
      {group(
        msg("Ổ đĩa"),
        places.drives.map((d) => {
          const used = d.free !== null && d.total ? 1 - d.free / d.total : undefined;
          const name = d.path.replace(/\\$/, "");
          return branch(
            d.path,
            name,
            <button className="place drive" {...place(d.path)}>
              <Icon name="drive" />
              <span>
                <span className="drive-name">
                  <bdi>{name}</bdi>
                  {d.free !== null && <small>{t("{0} trống", formatSize(d.free))}</small>}
                </span>
                {used !== undefined && (
                  <span className={used >= NEARLY_FULL ? "meter full" : "meter"} aria-hidden="true">
                    <span style={{ width: `${Math.round(used * 100)}%` }} />
                  </span>
                )}
              </span>
            </button>,
          );
        }),
      )}
      {group(
        msg("Thiết bị"),
        devices.map((d) => (
          <button key={d.parsing} className="place" {...place(devicePath(d.name, d.parsing))}>
            <Icon name="drive" />
            <span>{d.name}</span>
          </button>
        )),
      )}
      {group(
        "Linux",
        places.wsl.map((w) =>
          branch(
            w.path,
            w.name,
            <button className="place" title={w.path} {...place(w.path)}>
              <Icon name="drive" />
              <span>{w.name}</span>
            </button>,
          ),
        ),
      )}
      {group(
        "Web",
        WEBSITES.map((w) => (
          <button key={w.path} className="place root" {...place(w.path)}>
            <Icon name="cloud" />
            <span>{w.label}</span>
          </button>
        )),
      )}
      <button className="place root apart" {...place(NET)}>
        <Icon name="apps" />
        <span>{t("Mạng")}</span>
      </button>
      <button className="place root" {...place(BIN)}>
        <Icon name="trash" />
        <span>{t("Thùng rác")}</span>
      </button>
      {menu && <Menu at={menu.at} label={t("Lệnh cho mục ở cột trái")} entries={entries(menu)} onClose={() => setMenu(undefined)} />}
      {renaming && (
        <PromptDialog
          title={t("Đổi tên ổ {0}", renaming.replace(/\\$/, ""))}
          value=""
          onDone={(label) => {
            setRenaming(undefined);
            void ipc.driveRename(renaming, label).then(() => setChanges((n) => n + 1), fail);
          }}
          onClose={() => setRenaming(undefined)}
        />
      )}
    </nav>
  );
}
