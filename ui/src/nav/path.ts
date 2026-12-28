/** Đường dẫn thư mục của Windows, để vẽ từng cấp và đi lên thư mục cha. */
export interface Crumb {
  label: string;
  path: string;
}

// Win32 đọc nhầm những tên này sang chỗ khác nếu đường dẫn thiếu tiền tố `\\?\`.
const misread = (name: string) => /[. ]$/.test(name) || /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(name);

/** Trang Home: không phải thư mục, nhưng đi lại trong tab và lịch sử như một đường dẫn. */
export const HOME = "sfe:home";
/** Trang Thùng rác, cũng là trang ảo như Home. */
export const BIN = "sfe:bin";
/** Máy này (cả điện thoại, máy ảnh) và Mạng: duyệt qua Shell của Windows. */
export const PC = "sfe:pc";
export const NET = "sfe:net";
/** Thư viện của Windows, và mọi ảnh trong thư mục Ảnh. */
export const LIB = "sfe:libraries";
export const GALLERY = "sfe:gallery";

export function crumbs(path: string): Crumb[] {
  if (path === HOME) return [{ label: "Home", path }];
  if (path === BIN) return [{ label: "Thùng rác", path }];
  if (path === PC) return [{ label: "Máy này", path }];
  if (path === NET) return [{ label: "Mạng", path }];
  if (path === LIB) return [{ label: "Thư viện", path }];
  if (path === GALLERY) return [{ label: "Gallery", path }];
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

const comparable = (path: string) => path.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();

/** Hai đường dẫn cùng chỉ một thư mục, không phân biệt hoa thường, "/" và dấu "\" cuối. */
export const samePath = (a: string, b: string) => comparable(a) === comparable(b);
