/** Folder tree of compared items, kept as plain nodes `{ entry, name, depth, children, differs }`. */

const names = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export function buildTree(entries) {
  const root = { rel: "", depth: -1, children: [] };
  const folders = new Map([["", root]]);
  const nodeOf = (rel) => rel.slice(rel.lastIndexOf("\\") + 1);
  /** Folder node, created if the listing stopped before reporting it. */
  const folder = (rel) => {
    // Windows ignores case, and the two sides may spell a folder differently.
    const key = rel.toLowerCase();
    let node = folders.get(key);
    if (!node) {
      const parent = folder(rel.slice(0, Math.max(0, rel.lastIndexOf("\\"))));
      node = { rel, name: nodeOf(rel), depth: parent.depth + 1, children: [], entry: { rel, status: "same", isFolder: true, leftSize: null, rightSize: null, leftModifiedMs: null, rightModifiedMs: null } };
      folders.set(key, node);
      parent.children.push(node);
    }
    return node;
  };
  for (const entry of entries) {
    if (entry.isFolder) folder(entry.rel).entry = entry;
    else {
      const parent = folder(entry.rel.slice(0, Math.max(0, entry.rel.lastIndexOf("\\"))));
      parent.children.push({ rel: entry.rel, name: nodeOf(entry.rel), depth: parent.depth + 1, entry });
    }
  }
  const settle = (node) => {
    node.children?.forEach(settle);
    node.children?.sort((a, b) => !!b.entry.isFolder - !!a.entry.isFolder || names.compare(a.name, b.name));
    node.differs = (!!node.entry && node.entry.status !== "same") || !!node.children?.some((c) => c.differs);
  };
  settle(root);
  return root;
}

/** Visible nodes from top to bottom. */
export function flatten(root, { closed, onlyDifferences }) {
  const out = [];
  const walk = (node) => {
    for (const child of node.children) {
      if (onlyDifferences && !child.differs) continue;
      out.push(child);
      if (child.children && !closed.has(child.rel)) walk(child);
    }
  };
  walk(root);
  return out;
}

const onSide = (side, status) => status !== (side === "left" ? "onlyRight" : "onlyLeft");

/** What to copy to `to` for the picked nodes: only differing items that exist on the other side. */
export function toCopy(picked, to) {
  const from = to === "left" ? "right" : "left";
  const out = new Set();
  const add = (node) => {
    const { status } = node.entry;
    if (status !== "same" && status !== "unknown") {
      if (onSide(from, status)) out.add(node.rel);
    } else node.children?.forEach(add);
  };
  picked.forEach(add);
  return [...out];
}

export const canOpen = ({ isFolder, leftSize, rightSize }) => !isFolder && leftSize !== null && rightSize !== null;
