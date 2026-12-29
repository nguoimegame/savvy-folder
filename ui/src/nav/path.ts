import { lang, t } from "../i18n";

/** Đường dẫn thư mục của Windows, để vẽ từng cấp và đi lên thư mục cha. */
interface Crumb {
  label: string;
  path: string;
}

// Win32 đọc nhầm những tên này sang chỗ khác nếu đường dẫn thiếu tiền tố `\\?\`.
const misread = (name: string) => /[. ]$/.test(name) || /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(name);

/** Trang Home: không phải thư mục, nhưng đi lại trong tab và lịch sử như một đường dẫn. */
export const HOME = "sfe:home";
/** Trang Thùng rác, cũng là trang ảo như Home. */
export const BIN = "sfe:bin";
/** Mạng: duyệt qua Shell của Windows. */
export const NET = "sfe:net";
/** Một điện thoại hay máy ảnh: tên để hiện, rồi tên Shell đọc được. */
const DEVICE = "sfe:dev:";
export const devicePath = (name: string, parsing: string) => `${DEVICE}${encodeURIComponent(name)}|${parsing}`;
export function deviceOf(path: string): { name: string; parsing: string } | undefined {
  if (!path.startsWith(DEVICE)) return undefined;
  const at = path.indexOf("|");
  return { name: decodeURIComponent(path.slice(DEVICE.length, at)), parsing: path.slice(at + 1) };
}
/** Mọi ảnh trong thư mục Ảnh. */
export const GALLERY = "sfe:gallery";
/** Bản tiếng Việt giữ hai tên này như File Explorer. */
export const HOME_LABEL = lang === "vi" ? "Home" : t("Trang chủ");
export const GALLERY_LABEL = lang === "vi" ? "Gallery" : t("Thư viện ảnh");

export function crumbs(path: string): Crumb[] {
  if (path === HOME) return [{ label: HOME_LABEL, path }];
  if (path === BIN) return [{ label: t("Thùng rác"), path }];
  if (path === NET) return [{ label: t("Mạng"), path }];
  if (path === GALLERY) return [{ label: GALLERY_LABEL, path }];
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

/** Mục `name` nằm trong `folder`. */
export const joinPath = (folder: string, name: string) => `${folder.replace(/\\$/, "")}\\${name}`;

/** Tên cuối của đường dẫn. */
export const nameOf = (path: string): string => path.replace(/\\+$/, "").split("\\").pop()!;

const comparable = (path: string) => path.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();

/** Hai đường dẫn cùng chỉ một thư mục, không phân biệt hoa thường, "/" và dấu "\" cuối. */
export const samePath = (a: string, b: string) => comparable(a) === comparable(b);
