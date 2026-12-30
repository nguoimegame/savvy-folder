//! Squarified treemap layout (Bruls, Huizing, van Wijk): one tile per folder or file, area
//! proportional to size.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::{Component, Path, Prefix};

use serde::{Deserialize, Serialize};

use super::filter::Filter;
use super::scan::Space;
use super::tree::{DIR, ROOT, SpaceRow, Tree, UNREADABLE};
use crate::clock::now_ms;
use crate::error::{ErrorCode, SfeError};
use crate::listing::Kind;
use crate::places;

/// Label height of a folder tile.
const LABEL: f32 = 18.0;
/// Folder tiles smaller than this (width, height) omit the label.
const LABEL_FROM: (f32, f32) = (60.0, 40.0);
/// Padding around child tiles.
const PAD: f32 = 2.0;
/// Items whose tile would be smaller than this many px² are grouped together.
const MIN_AREA: f64 = 36.0;
/// Fraction of the parent folder's area given to each unreadable folder with no counted size.
/// For display only: the tile's size remains 0.
const HIDDEN_SHARE: f64 = 1.0 / 200.0;
/// Minimum side length of such a tile when the parent box has room, enough to show hatching.
const HIDDEN_SIDE: f32 = 12.0;
const MAX_TILES: usize = 4_000;
const MAX_DEPTH: u8 = 8;

/// Layout request for the `focus` folder inside a `width` x `height` px box. `depth` is the
/// number of levels, clamped to 1..=8.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TileRequest {
    pub focus: u32,
    pub width: f32,
    pub height: f32,
    pub depth: u8,
    pub filter: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TileKind {
    Folder,
    File,
    Rest,
    Free,
}

/// One tile, coordinates relative to the frame corner. `depth` is 1 for direct children of
/// `focus`. For `Rest` tiles: `id` is the containing folder and `files` is the grouped item
/// count. For `Free` tiles: `id` is the root.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    pub id: u32,
    pub kind: TileKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub depth: u8,
    pub name: String,
    pub ext: String,
    pub size: u64,
    pub files: u64,
    pub unreadable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TileMap {
    pub version: u64,
    pub focus: SpaceRow,
    pub tiles: Vec<Tile>,
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn area(self) -> f64 {
        f64::from(self.w) * f64::from(self.h)
    }

    /// Interior of a folder tile where child tiles are placed.
    fn inner(self) -> Rect {
        let top = if self.w >= LABEL_FROM.0 && self.h >= LABEL_FROM.1 { LABEL } else { PAD };
        Rect {
            x: self.x + PAD,
            y: self.y + top,
            w: (self.w - 2.0 * PAD).max(0.0),
            h: (self.h - top - PAD).max(0.0),
        }
    }
}

/// Worst aspect ratio in a strip of length `side` and total area `sum`, given the largest and
/// smallest tiles.
fn worst(largest: f64, smallest: f64, sum: f64, side: f64) -> f64 {
    let (side, sum) = (side * side, sum * sum);
    (side * largest / sum).max(sum / (side * smallest))
}

/// Partitions `area` into near-square tiles with areas proportional to `sizes`, in order.
/// `sizes` must be descending and greater than 0.
fn squarify(sizes: &[u64], area: Rect) -> Vec<Rect> {
    let total: f64 = sizes.iter().map(|&s| s as f64).sum();
    let scale = area.area() / total;
    // Compute in f64 so rounding error does not accumulate across thousands of tiles.
    let (mut x, mut y) = (f64::from(area.x), f64::from(area.y));
    let (mut w, mut h) = (f64::from(area.w), f64::from(area.h));
    let mut rects = Vec::with_capacity(sizes.len());
    let mut start = 0;
    while start < sizes.len() {
        // New strip runs along the short side; keep adding tiles until the worst aspect ratio gets worse.
        let side = w.min(h);
        let largest = sizes[start] as f64 * scale;
        let mut sum = largest;
        let mut ratio = worst(largest, largest, sum, side);
        let mut end = start + 1;
        while end < sizes.len() {
            let next = sizes[end] as f64 * scale;
            let grown = worst(largest, next, sum + next, side);
            if grown > ratio {
                break;
            }
            (sum, ratio, end) = (sum + next, grown, end + 1);
        }
        let column = w >= h;
        // The last strip and last tile in each strip take the remaining space to avoid gaps or overflow.
        let thick = if end == sizes.len() { if column { w } else { h } } else { sum / side };
        let mut at = if column { y } else { x };
        let stop = at + side;
        for i in start..end {
            let next = if i + 1 == end { stop } else { at + sizes[i] as f64 * scale / thick };
            let (left, top, right, bottom) =
                if column { (x, at, x + thick, next) } else { (at, y, next, y + thick) };
            let (left, top) = (left as f32, top as f32);
            rects.push(Rect { x: left, y: top, w: right as f32 - left, h: bottom as f32 - top });
            at = next;
        }
        if column {
            (x, w) = (x + thick, (w - thick).max(0.0));
        } else {
            (y, h) = (y + thick, (h - thick).max(0.0));
        }
        start = end;
    }
    rects
}

/// Drive letter when `root` is a drive root.
fn drive_letter(root: &Path) -> Option<u8> {
    let mut parts = root.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return None };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return None };
    (parts.next() == Some(Component::RootDir) && parts.next().is_none()).then_some(letter)
}

fn free_space(root: &Path) -> Option<u64> {
    places::drive(drive_letter(root)?).free
}

/// Filtered size and file count of `focus` and every node beneath it, indexed by `id - focus`.
/// Follows child links to skip removed nodes, then sums bottom-up to parents; leaves the tree
/// unchanged.
fn filtered(tree: &Tree, focus: u32, filter: &Filter) -> Vec<(u64, u32)> {
    let mut order = vec![focus];
    let mut at = 0;
    while at < order.len() {
        order.extend(tree.children(order[at]));
        at += 1;
    }
    // Children always have higher IDs than parents, so no node under `focus` precedes it.
    let mut sums = vec![(0u64, 0u32); tree.len() - focus as usize];
    let mut name = String::new();
    for &id in order.iter().rev() {
        let node = tree.node(id).expect("nút trong cây");
        let slot = (id - focus) as usize;
        if node.flags & DIR == 0 {
            if filter.uses_names() {
                name.clear();
                let wide = tree.name(id).iter().copied();
                name.extend(char::decode_utf16(wide).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
            }
            if filter.matches(&name, node.size, node.modified_ms) {
                sums[slot] = (node.size, 1);
            }
        }
        if id != focus {
            let (size, files) = sums[slot];
            let parent = &mut sums[(node.parent - focus) as usize];
            parent.0 += size;
            parent.1 += files;
        }
    }
    sums
}

/// This folder, or some folder beneath it, could not be read.
fn holds_unreadable(tree: &Tree, id: u32) -> bool {
    let flags = |id| tree.node(id).map_or(0, |n| n.flags);
    let mut stack = vec![id];
    while let Some(at) = stack.pop() {
        if flags(at) & UNREADABLE != 0 {
            return true;
        }
        stack.extend(tree.children(at).filter(|&c| flags(c) & DIR != 0));
    }
    false
}

/// Cuts a strip of width `thick` from the long side of `area`; returns (remainder, strip).
fn split_off(area: Rect, thick: f32) -> (Rect, Rect) {
    let Rect { x, y, w, h } = area;
    if w >= h {
        (Rect { w: w - thick, ..area }, Rect { x: x + w - thick, y, w: thick, h })
    } else {
        (Rect { h: h - thick, ..area }, Rect { x, y: y + h - thick, w, h: thick })
    }
}

/// One entry of a folder being laid out.
enum Part {
    Node(u32),
    /// Grouped small items, along with the item count.
    Rest(u64),
    Free,
}

struct Layout<'a> {
    tree: &'a Tree,
    focus: u32,
    /// Filtered totals; `None` when unfiltered.
    sums: Option<Vec<(u64, u32)>>,
    max_depth: u8,
    tiles: Vec<Tile>,
    /// Folder tile queued for subdivision, largest first: (area as bits, index in `tiles`).
    open: BinaryHeap<(u64, Reverse<usize>)>,
}

impl Layout<'_> {
    /// Size and file count used for layout.
    fn totals(&self, id: u32) -> (u64, u32) {
        match &self.sums {
            Some(sums) => sums[(id - self.focus) as usize],
            None => self.tree.node(id).map_or((0, 0), |n| (n.size, n.files)),
        }
    }

    /// Adds tiles for the children of `folder` inside `area`. `free` is free space, non-zero only at
    /// the drive root.
    fn fill(&mut self, folder: u32, area: Rect, depth: u8, free: u64) {
        if area.area() < MIN_AREA {
            return;
        }
        // 0-byte items have no area and get no tile, except unreadable folders (or folders containing
        // them) when unfiltered: users need to see that part of the tree could not be measured.
        let (mut items, mut hidden) = (Vec::new(), Vec::new());
        for id in self.tree.children(folder) {
            let size = self.totals(id).0;
            if size > 0 {
                items.push((size, id));
            } else if self.sums.is_none()
                && self.tree.unreadable() > 0
                && self.tree.node(id).is_some_and(|n| n.flags & DIR != 0)
                && holds_unreadable(self.tree, id)
            {
                hidden.push(id);
            }
        }
        let total = items.iter().map(|&(size, _)| size).sum::<u64>() + free;
        // Reserve space for them first so they are not grouped or dropped by the tile limit.
        let extra = usize::from(free > 0);
        let (area, overflow) = self.fill_hidden(folder, hidden, area, depth, (items.len() + extra).min(extra + 2));
        if total == 0 {
            return;
        }
        let smallest = MIN_AREA / area.area() * total as f64;
        let (mut rest_size, mut rest_count) = (0u64, 0u64);
        items.retain(|&(size, _)| {
            let keep = size as f64 >= smallest;
            if !keep {
                rest_size += size;
                rest_count += 1;
            }
            keep
        });

        let larger_first = |a: &(u64, u32), b: &(u64, u32)| b.0.cmp(&a.0).then(a.1.cmp(&b.1));
        // If space is insufficient, keep the largest items and reserve one tile for the grouped rest.
        let room = MAX_TILES - self.tiles.len();
        if items.len() + extra + usize::from(rest_count > 0) > room {
            if room < extra + 2 {
                return;
            }
            let keep = room - extra - 1;
            items.select_nth_unstable_by(keep, larger_first);
            for (size, _) in items.drain(keep..) {
                rest_size += size;
                rest_count += 1;
            }
        }
        items.sort_unstable_by(larger_first);
        // Unmeasured folders that do not fit count toward the grouped item count if a rest tile exists.
        if rest_size > 0 {
            rest_count += overflow;
        }

        let mut parts: Vec<(u64, Part)> = items.into_iter().map(|(size, id)| (size, Part::Node(id))).collect();
        for (size, part) in [(rest_size, Part::Rest(rest_count)), (free, Part::Free)] {
            if size > 0 {
                let at = parts.partition_point(|p| p.0 >= size);
                parts.insert(at, (size, part));
            }
        }
        let sizes: Vec<u64> = parts.iter().map(|p| p.0).collect();
        for (rect, (size, part)) in squarify(&sizes, area).into_iter().zip(parts) {
            self.push(folder, rect, depth, size, part);
        }
    }

    /// Places tiles for unmeasured folders into a strip along `area`, or all of `area` when no other
    /// items remain (`others` = 0). `others` is the number of tiles to reserve for the rest.
    /// Returns the remaining box and the number of folders that did not fit.
    fn fill_hidden(&mut self, folder: u32, mut ids: Vec<u32>, area: Rect, depth: u8, others: usize) -> (Rect, u64) {
        if ids.is_empty() {
            return (area, 0);
        }
        let cap = if others > 0 { area.area() / 2.0 } else { area.area() };
        let smallest = f64::from(HIDDEN_SIDE * HIDDEN_SIDE);
        let fit = ((cap / smallest) as usize).max(1);
        let shown = ids.len().min(fit).min((MAX_TILES - self.tiles.len()).saturating_sub(others));
        let overflow = (ids.len() - shown) as u64;
        if shown == 0 {
            return (area, overflow);
        }
        ids.sort_unstable();
        ids.truncate(shown);
        let (rest, band) = if others > 0 {
            let long = area.w.max(area.h);
            let want = (area.area() * HIDDEN_SHARE).max(smallest) * shown as f64;
            let thick = (want.min(cap) / f64::from(area.w.min(area.h))) as f32;
            split_off(area, thick.max(HIDDEN_SIDE).min(long / 2.0))
        } else {
            (Rect { w: 0.0, h: 0.0, ..area }, area)
        };
        for (rect, id) in squarify(&vec![1; shown], band).into_iter().zip(ids) {
            self.push(folder, rect, depth, 0, Part::Node(id));
        }
        (rest, overflow)
    }

    fn push(&mut self, folder: u32, rect: Rect, depth: u8, size: u64, part: Part) {
        let Rect { x, y, w, h } = rect;
        let mut tile = Tile {
            id: folder,
            kind: TileKind::Rest,
            x,
            y,
            w,
            h,
            depth,
            name: String::new(),
            ext: String::new(),
            size,
            files: 0,
            unreadable: false,
        };
        match part {
            Part::Node(id) => {
                let row = self.tree.row(id).expect("nút trong cây");
                tile.id = id;
                tile.kind = if row.kind == Kind::Folder { TileKind::Folder } else { TileKind::File };
                tile.name = row.name;
                tile.ext = row.ext;
                tile.files = u64::from(self.totals(id).1);
                tile.unreadable = self.tree.node(id).is_some_and(|n| n.flags & UNREADABLE != 0);
                if tile.kind == TileKind::Folder && depth < self.max_depth {
                    // Values are positive, so bit order matches numeric order.
                    self.open.push((rect.area().to_bits(), Reverse(self.tiles.len())));
                }
            }
            Part::Rest(count) => {
                tile.files = count;
                tile.name = format!("{count} mục nhỏ");
            }
            Part::Free => {
                tile.kind = TileKind::Free;
                tile.name = "Còn trống".into();
            }
        }
        self.tiles.push(tile);
    }
}

/// Row for the viewed folder and the tiles inside it, with parent tiles before child tiles.
fn map(
    tree: &Tree,
    request: &TileRequest,
    filter: &Filter,
    free: Option<u64>,
) -> Result<(SpaceRow, Vec<Tile>), SfeError> {
    let focus = request.focus;
    let mut row = tree
        .row(focus)
        .ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Không tìm thấy thư mục hoặc file."))?;
    let mut layout = Layout {
        tree,
        focus,
        sums: (!filter.is_empty()).then(|| filtered(tree, focus, filter)),
        max_depth: request.depth.clamp(1, MAX_DEPTH),
        tiles: Vec::new(),
        open: BinaryHeap::new(),
    };
    let (size, files) = layout.totals(focus);
    (row.size, row.files) = (size, u64::from(files));

    let (width, height) = (request.width, request.height);
    if width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite() {
        let frame = Rect { x: 0.0, y: 0.0, w: width, h: height };
        layout.fill(focus, frame, 1, free.unwrap_or(0));
        while let Some((_, Reverse(at))) = layout.open.pop() {
            if layout.tiles.len() >= MAX_TILES {
                break;
            }
            let Tile { id, x, y, w, h, depth, .. } = layout.tiles[at];
            layout.fill(id, Rect { x, y, w, h }.inner(), depth + 1, 0);
        }
    }
    Ok((row, layout.tiles))
}

impl Space {
    /// Tiles for `focus` inside `width` x `height`. Does not touch disk while holding the tree lock.
    pub fn tiles(&self, request: &TileRequest) -> Result<TileMap, SfeError> {
        let filter = Filter::parse(&request.filter, now_ms())?;
        // Free space only makes sense when viewing the entire drive without a filter.
        let free = if request.focus == ROOT && filter.is_empty() { free_space(&self.root) } else { None };
        let state = self.lock();
        let (focus, tiles) = map(&state.tree, request, &filter, free)?;
        Ok(TileMap { version: state.version, focus, tiles })
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    const FRAME: Rect = Rect { x: 0.0, y: 0.0, w: 6.0, h: 4.0 };

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().collect()
    }

    fn request(width: f32, height: f32) -> TileRequest {
        TileRequest { focus: ROOT, width, height, depth: 3, filter: String::new() }
    }

    #[test]
    fn squarify_fills_the_area() {
        let sizes = [6, 6, 4, 3, 2, 2, 1];
        let rects = squarify(&sizes, FRAME);
        assert_eq!(rects.len(), sizes.len());
        for (i, (r, size)) in rects.iter().zip(sizes).enumerate() {
            assert!((r.w * r.h - size as f32).abs() < 0.01, "{i}: {r:?}");
            assert!(r.x >= -0.001 && r.y >= -0.001 && r.x + r.w <= 6.001 && r.y + r.h <= 4.001, "{r:?}");
            // Tiles should be near-square, not long strips.
            assert!(r.w.max(r.h) / r.w.min(r.h) < 3.0, "{r:?}");
            for o in &rects[i + 1..] {
                let across = (r.x + r.w).min(o.x + o.w) - r.x.max(o.x);
                let down = (r.y + r.h).min(o.y + o.h) - r.y.max(o.y);
                assert!(across < 0.001 || down < 0.001, "{r:?} chồng lên {o:?}");
            }
        }
    }

    #[test]
    fn squarify_scales_sizes_to_the_area() {
        let rects = squarify(&[3, 1], Rect { x: 10.0, y: 20.0, w: 200.0, h: 100.0 });
        assert_eq!(rects.iter().map(|r| r.w * r.h).collect::<Vec<_>>(), [15000.0, 5000.0]);
        assert_eq!((rects[0].x, rects[0].y), (10.0, 20.0));
    }

    #[test]
    fn squarify_of_nothing_is_empty() {
        assert!(squarify(&[], FRAME).is_empty());
    }

    #[test]
    fn only_a_drive_root_has_free_space() {
        assert_eq!(drive_letter(Path::new(r"D:\")), Some(b'D'));
        // The standard library returns uppercase.
        assert_eq!(drive_letter(Path::new(r"d:\")), Some(b'D'));
        assert_eq!(drive_letter(Path::new(r"D:\x")), None);
        assert_eq!(drive_letter(Path::new(r"\\may\chia-se")), None);
    }

    #[test]
    fn free_space_is_a_tile_of_the_unfiltered_root() {
        let mut tree = Tree::new(&wide(r"D:\"));
        let dir = tree.add(ROOT, &wide("d"), DIR, 0, 0);
        tree.add(dir, &wide("f"), 0, 100, 0);
        let (focus, tiles) = map(&tree, &request(400.0, 400.0), &Filter::default(), Some(300)).unwrap();
        assert_eq!(focus.size, 100);
        let free = tiles.iter().find(|t| t.kind == TileKind::Free).unwrap();
        assert_eq!((free.id, free.size, free.files, free.depth, free.name.as_str()), (ROOT, 300, 0, 1, "Còn trống"));
        assert!((free.w * free.h - 120_000.0).abs() < 1.0, "{free:?}");
        assert_eq!(tiles.len(), 3);
    }

    #[test]
    fn biggest_folders_are_opened_first() {
        let mut tree = Tree::new(&wide("x"));
        // Smaller folder is added first so expansion order differs from insertion order.
        let small = tree.add(ROOT, &wide("small"), DIR, 0, 0);
        let big = tree.add(ROOT, &wide("big"), DIR, 0, 0);
        for _ in 0..3000 {
            tree.add(small, &wide("s"), 0, 1, 0);
            tree.add(big, &wide("b"), 0, 2, 0);
        }
        let (_, tiles) = map(&tree, &request(4000.0, 3000.0), &Filter::default(), None).unwrap();
        assert_eq!(tiles.len(), MAX_TILES);
        let count = |name: &str| tiles.iter().filter(|t| t.name == name).count();
        assert_eq!(count("b"), 3000);
        // 998 slots left: 997 files and one grouped tile.
        assert_eq!(count("s"), 997);
        let rest: Vec<&Tile> = tiles.iter().filter(|t| t.kind == TileKind::Rest).collect();
        assert_eq!(rest.len(), 1);
        assert_eq!((rest[0].id, rest[0].files, rest[0].depth), (small, 2003, 2));
    }

    #[test]
    fn unreadable_folder_is_flagged_on_its_tile() {
        let mut tree = Tree::new(&wide("x"));
        let dir = tree.add(ROOT, &wide("d"), DIR, 0, 0);
        tree.add(dir, &wide("f"), 0, 100, 0);
        tree.set_unreadable(dir, true);
        let (_, tiles) = map(&tree, &request(400.0, 400.0), &Filter::default(), None).unwrap();
        assert!(tiles[0].unreadable && !tiles[1].unreadable, "{tiles:?}");
    }

    /// Adds an empty unreadable folder.
    fn denied(tree: &mut Tree, parent: u32, name: &str) -> u32 {
        let id = tree.add(parent, &wide(name), DIR, 0, 0);
        tree.set_unreadable(id, true);
        id
    }

    #[test]
    fn unreadable_folder_is_not_merged_into_rest() {
        let mut tree = Tree::new(&wide("x"));
        tree.add(ROOT, &wide("big"), 0, 1 << 20, 0);
        for _ in 0..5000 {
            tree.add(ROOT, &wide("s"), 0, 1, 0);
        }
        denied(&mut tree, ROOT, "kin");
        // Small box: 1/200 of it is only a 6x6 tile, so the tile must be expanded to stay visible.
        for (width, height) in [(800.0, 600.0), (100.0, 80.0)] {
            let (focus, tiles) = map(&tree, &request(width, height), &Filter::default(), None).unwrap();
            assert_eq!((focus.size, focus.files), ((1 << 20) + 5000, 5001));
            let kin = tiles.iter().find(|t| t.name == "kin").unwrap();
            assert!(kin.w >= 12.0 && kin.h >= 12.0, "{kin:?}");
            let rest = tiles.iter().find(|t| t.kind == TileKind::Rest).unwrap();
            assert_eq!((rest.files, rest.size), (5000, 5000));
        }
    }

    #[test]
    fn unreadable_folder_keeps_its_slot_under_the_tile_cap() {
        let mut tree = Tree::new(&wide("x"));
        denied(&mut tree, ROOT, "kin");
        for _ in 0..20_000 {
            tree.add(ROOT, &wide("f"), 0, 10, 0);
        }
        let (_, tiles) = map(&tree, &request(4000.0, 3000.0), &Filter::default(), None).unwrap();
        assert_eq!(tiles.len(), MAX_TILES);
        assert_eq!(tiles.iter().filter(|t| t.name == "kin").count(), 1);
    }

    #[test]
    fn many_unreadable_folders_share_the_room_there_is() {
        let mut tree = Tree::new(&wide("x"));
        tree.add(ROOT, &wide("f"), 0, 1000, 0);
        for i in 0..500 {
            denied(&mut tree, ROOT, &format!("kin {i}"));
        }
        let (_, tiles) = map(&tree, &request(100.0, 80.0), &Filter::default(), None).unwrap();
        let hidden = tiles.iter().filter(|t| t.unreadable).count();
        // Their strip takes at most half the box.
        assert!((1..=27).contains(&hidden), "{hidden}");
        let file = tiles.iter().find(|t| t.name == "f").unwrap();
        assert!(file.w * file.h >= 3999.0, "{file:?}");
        for t in &tiles {
            assert!(t.x >= -0.01 && t.y >= -0.01 && t.x + t.w <= 100.01 && t.y + t.h <= 80.01, "{t:?}");
        }
    }

    /// cargo test -p sfe-core --release --lib layout -- --ignored --nocapture
    #[test]
    #[ignore = "đo thời gian; chạy với --release"]
    fn tiles_of_a_hundred_thousand_sized_files() {
        let mut tree = Tree::new(&wide("x"));
        let flat = tree.add(ROOT, &wide("phẳng"), DIR, 0, 0);
        for i in 0..50_000u64 {
            tree.add(flat, &wide(&format!("Tài liệu báo cáo {i}.docx")), 0, 1 + i * 37 % 100_000, 0);
        }
        for d in 0..500 {
            let dir = tree.add(ROOT, &wide(&format!("thư mục {d}")), DIR, 0, 0);
            for i in 0..100u64 {
                tree.add(dir, &wide(&format!("Ảnh {i}.jpg")), 0, 1 + i * i * 911, 0);
            }
        }
        // Like cloud-only OneDrive: all 0 bytes, must traverse everything to find unreadable folders.
        let cloud = tree.add(ROOT, &wide("đám mây"), DIR, 0, 0);
        for d in 0..500 {
            let dir = tree.add(cloud, &wide(&format!("{d}")), DIR, 0, 0);
            for i in 0..100 {
                tree.add(dir, &wide(&format!("{i}")), 0, 0, 0);
            }
        }
        denied(&mut tree, cloud, "kin");
        for filter in ["", "*.docx", "bao cao;>1kb"] {
            let parsed = Filter::parse(filter, 0).unwrap();
            let mut times: Vec<Duration> = Vec::new();
            let mut count = 0;
            for _ in 0..5 {
                let start = Instant::now();
                count = map(&tree, &request(1200.0, 700.0), &parsed, None).unwrap().1.len();
                times.push(start.elapsed());
            }
            times.sort();
            println!("filter={filter:?} tiles={count} median={:?} max={:?}", times[2], times[4]);
            assert!(times[2] < Duration::from_millis(50));
        }
    }
}
