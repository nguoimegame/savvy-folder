import { useEffect, useState, type MouseEvent, type ReactNode } from "react";
import { Icon, type IconName } from "../Icon";
import type { Folder, Ipc, Places, SfeError } from "../ipc";
import { formatSize } from "../listing/format";
import { type Entry, Menu, type Point } from "../menu/Menu";
import { PromptDialog } from "../ops/ConfirmDialog";
import { BIN, HOME, NET, PC, samePath, GALLERY, LIB } from "./path";
import { Tree } from "./Tree";

const ICONS: Record<Folder["kind"], IconName> = { downloads: "folder", documents: "doc", desktop: "app", pictures: "image", music: "audio", videos: "video", onedrive: "folder", home: "folder" };

/** Ổ dùng từ chừng này trở lên thì báo bằng màu. */
const NEARLY_FULL = 0.9;

interface Props {
  ipc: Ipc;
  path: string;
  showHidden: boolean;
  /** Đổi thì đọc lại danh sách ghim. */
  pins: number;
  onGo(path: string): void;
  onNewTab(path: string): void;
  onNewWindow(path: string): void;
  onPinned(): void;
  onError(message: string): void;
}

export function Sidebar({ ipc, path, showHidden, pins, onGo, onNewTab, onNewWindow, onPinned, onError }: Props) {
  const [places, setPlaces] = useState<Places>({ folders: [], pinned: [], drives: [], wsl: [] });
  const [menu, setMenu] = useState<{ at: Point; path: string; pinned: boolean }>();
  const [renaming, setRenaming] = useState<string>();
  const [changes, setChanges] = useState(0);

  useEffect(() => {
    // Đọc lại khi quay về cửa sổ: USB vừa cắm, dung lượng vừa đổi, cửa sổ khác vừa ghim.
    const load = () => void ipc.places().then(setPlaces, () => {});
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [ipc, pins, changes]);

  // Cắm hay rút ổ lúc app đang mở: chỉ hỏi chữ ổ (rẻ), đổi mới đọc lại cả cột.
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

  /** Phần chung của mọi mục: mở, mở bằng nút giữa, menu. */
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
  /** Kéo một mục ghim thả lên mục ghim khác để đổi thứ tự. */
  const hold = (e: MouseEvent, path: string) => {
    if (e.button !== 0) return;
    const drop = (up: globalThis.MouseEvent) => {
      window.removeEventListener("mouseup", drop);
      const before = (up.target as Element).closest?.<HTMLElement>("[data-pin]")?.dataset.pin;
      if (before && before !== path) void ipc.movePin(path, before).then(() => setChanges((n) => n + 1), fail);
    };
    window.addEventListener("mouseup", drop);
  };
  /** Lệnh riêng của ổ đĩa. */
  const driveEntries = (at: string): Entry[] => {
    const drive = places.drives.find((d) => d.path === at);
    if (!drive) return [];
    return [
      "-",
      ...(drive.removable ? [{ label: "Đẩy ổ ra", run: () => void ipc.driveCommand(at, "Eject").then(() => setChanges((n) => n + 1), fail) }] : []),
      { label: "Đổi tên ổ…", icon: "rename", run: () => setRenaming(at) },
      // Ổ hệ thống thì Windows không cho format.
      ...(at.toUpperCase() === "C:\\" ? [] : [{ label: "Format…", run: () => void ipc.driveCommand(at, "Format").catch(fail) }]),
    ];
  };
  const entries = ({ path: at, pinned }: { path: string; pinned: boolean }): Entry[] => [
    { label: "Mở trong tab mới", icon: "open", run: () => onNewTab(at) },
    { label: "Mở trong cửa sổ mới", icon: "apps", run: () => onNewWindow(at) },
    ...driveEntries(at),
    ...(pinned
      ? (["-", { label: "Bỏ ghim", icon: "trash", run: () => void ipc.unpin(at).then(onPinned, (e: SfeError) => onError(e.message)) }] as Entry[])
      : []),
  ];

  /** Một mục ở cột trái cùng cây thư mục dưới nó. */
  const branch = (at: string, name: string, row: ReactNode) => (
    <Tree key={at} ipc={ipc} path={at} name={name} showHidden={showHidden} item={place}>
      {row}
    </Tree>
  );

  return (
    <nav className="side" aria-label="Vị trí" data-pin-here="">
      <button className="place root" {...place(HOME)}>
        <Icon name="home" />
        <span>Home</span>
      </button>
      <button className="place root" {...place(PC)}>
        <Icon name="drive" />
        <span>Máy này</span>
      </button>
      <button className="place root" {...place(LIB)}>
        <Icon name="folder" />
        <span>Thư viện</span>
      </button>
      <button className="place root" {...place(GALLERY)}>
        <Icon name="image" />
        <span>Gallery</span>
      </button>
      <button className="place root" {...place(NET)}>
        <Icon name="apps" />
        <span>Mạng</span>
      </button>
      <button className="place root" {...place(BIN)}>
        <Icon name="trash" />
        <span>Thùng rác</span>
      </button>
      {places.folders.map((f) =>
        branch(
          f.path,
          f.name,
          <button className="place" {...place(f.path)}>
            <Icon name={ICONS[f.kind] ?? "folder"} />
            <span>{f.name}</span>
          </button>,
        ),
      )}
      {places.pinned.length > 0 && <h2>Đã ghim</h2>}
      {places.pinned.map((p) =>
        branch(
          p.path,
          p.name,
          <button className="place" title={p.path} {...place(p.path, true)} data-pin={p.path} onMouseDown={(e) => (e.button === 1 ? e.preventDefault() : hold(e, p.path))}>
            <Icon name="folder" />
            <span>{p.name}</span>
          </button>,
        ),
      )}
      {places.drives.length > 0 && <h2>Ổ đĩa</h2>}
      {places.drives.map((d) => {
        const used = d.free !== null && d.total ? 1 - d.free / d.total : undefined;
        const name = d.path.replace(/\\$/, "");
        return branch(
          d.path,
          name,
          <button className="place drive" {...place(d.path)}>
            <Icon name="drive" />
            <span>
              <span className="drive-name">
                {name}
                {d.free !== null && <small>{formatSize(d.free)} trống</small>}
              </span>
              {used !== undefined && (
                <span className={used >= NEARLY_FULL ? "meter full" : "meter"} aria-hidden="true">
                  <span style={{ width: `${Math.round(used * 100)}%` }} />
                </span>
              )}
            </span>
          </button>,
        );
      })}
      {places.wsl.length > 0 && <h2>Linux</h2>}
      {places.wsl.map((w) =>
        branch(
          w.path,
          w.name,
          <button className="place" title={w.path} {...place(w.path)}>
            <Icon name="drive" />
            <span>{w.name}</span>
          </button>,
        ),
      )}
      {menu && <Menu at={menu.at} label="Lệnh cho mục ở cột trái" entries={entries(menu)} onClose={() => setMenu(undefined)} />}
      {renaming && (
        <PromptDialog
          title={`Đổi tên ổ ${renaming.replace(/\\$/, "")}`}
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
