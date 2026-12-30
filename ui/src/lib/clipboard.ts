/** Copy paths, one quoted path per line, like Windows "Copy as path". */
export const copyPathText = (paths: string[]) => navigator.clipboard.writeText(paths.map((p) => `"${p}"`).join("\r\n"));
