import { lang, t } from "../i18n";
import type { WebSite } from "../ipc";

/** Windows folder path, for rendering breadcrumb segments and navigating up to the parent. */
interface Crumb {
  label: string;
  path: string;
}

// Win32 misresolves these names elsewhere if the path lacks the `\\?\` prefix.
const misread = (name: string) => /[. ]$/.test(name) || /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(name);

/** Home page: not a folder, but navigates through tabs and history like a path. */
export const HOME = "sfe:home";
/** Recycle Bin page, also a virtual page like Home. */
export const BIN = "sfe:bin";
/** Network: browsed through the Windows Shell. */
export const NET = "sfe:net";
/** A phone or camera: display name, then the Shell parsing name. */
const DEVICE = "sfe:dev:";
export const devicePath = (name: string, parsing: string) => `${DEVICE}${encodeURIComponent(name)}|${parsing}`;
export function deviceOf(path: string): { name: string; parsing: string } | undefined {
  if (!path.startsWith(DEVICE)) return undefined;
  const at = path.indexOf("|");
  return { name: decodeURIComponent(path.slice(DEVICE.length, at)), parsing: path.slice(at + 1) };
}
/** All photos in the Pictures folder. */
export const GALLERY = "sfe:gallery";
/** Websites shown in the main pane. */
const WEB = "sfe:web:";
export const WEBSITES: { site: WebSite; label: string; path: string }[] = [
  { site: "google", label: "Google Drive", path: `${WEB}google` },
  { site: "onedrive", label: "OneDrive", path: `${WEB}onedrive` },
  { site: "dropbox", label: "Dropbox", path: `${WEB}dropbox` },
  { site: "mega", label: "MEGA", path: `${WEB}mega` },
  { site: "terabox", label: "TeraBox", path: `${WEB}terabox` },
];
export const websiteOf = (path: string) => WEBSITES.find((w) => w.path === path);
/** The Vietnamese locale keeps these two names as in File Explorer. */
export const HOME_LABEL = lang === "vi" ? "Home" : t("Trang chủ");
export const GALLERY_LABEL = lang === "vi" ? "Gallery" : t("Thư viện ảnh");

export function crumbs(path: string): Crumb[] {
  if (path === HOME) return [{ label: HOME_LABEL, path }];
  if (path === BIN) return [{ label: t("Thùng rác"), path }];
  if (path === NET) return [{ label: t("Mạng"), path }];
  if (path === GALLERY) return [{ label: GALLERY_LABEL, path }];
  const website = websiteOf(path);
  if (website) return [{ label: website.label, path }];
  const device = deviceOf(path);
  if (device) return [{ label: device.name, path }];
  const text = path.replace(/\//g, "\\");
  const prefix = /^\\\\\?\\(UNC\\)?/i.exec(text)?.[0] ?? "";
  let rest = text.slice(prefix.length);
  const unc = /UNC\\$/i.test(prefix) || (!prefix && rest.startsWith("\\\\"));
  let root: string;
  let label: string;
  if (unc) {
    const [server, share, ...names] = rest.split("\\").filter(Boolean);
    if (!share) return path ? [{ label: path, path }] : [];
    root = label = `\\\\${server}\\${share}`;
    rest = names.join("\\");
  } else {
    const drive = /^[a-z]:/i.exec(rest)?.[0];
    if (!drive) return path ? [{ label: path, path }] : [];
    label = drive;
    root = `${drive}\\`;
    rest = rest.slice(drive.length);
  }
  const names = rest.split("\\").filter(Boolean);
  return [{ label, path: root }].concat(
    names.map((name, i) => {
      const upTo = names.slice(0, i + 1);
      let full = `${root.replace(/\\$/, "")}\\${upTo.join("\\")}`;
      if (prefix && upTo.some(misread)) full = unc ? prefix + full.slice(2) : prefix + full;
      return { label: name, path: full };
    }),
  );
}

export const parentOf = (path: string): string | undefined => crumbs(path).at(-2)?.path;

/** Item `name` inside `folder`. */
export const joinPath = (folder: string, name: string) => `${folder.replace(/\\$/, "")}\\${name}`;

/** Final segment of the path. */
export const nameOf = (path: string): string => path.replace(/\\+$/, "").split("\\").pop()!;

const comparable = (path: string) => path.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();

/** Two paths refer to the same folder, ignoring case, "/" vs "\", and trailing "\". */
export const samePath = (a: string, b: string) => comparable(a) === comparable(b);
