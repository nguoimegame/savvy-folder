/** Chép đường dẫn, mỗi dòng một cái trong ngoặc kép, như "Copy as path" của Windows. */
export const copyPathText = (paths: string[]) => navigator.clipboard.writeText(paths.map((p) => `"${p}"`).join("\r\n"));
