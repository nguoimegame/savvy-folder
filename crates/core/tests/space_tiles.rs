//! Tile layout for the space map.
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use sfe_core::error::ErrorCode;
use sfe_core::space::{Space, SpaceEvent, Tile, TileKind, TileMap, TileRequest};
use tempfile::{TempDir, tempdir};

fn scan(dir: &Path) -> Arc<Space> {
    let (tx, rx) = mpsc::channel();
    let space = Space::open(dir, move |e| {
        let _ = tx.send(e);
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(60)).expect("không có sự kiện kết thúc") {
            SpaceEvent::Progress { .. } => {}
            SpaceEvent::Done { .. } => return space,
            event => panic!("{event:?}"),
        }
    }
}

fn write(path: PathBuf, len: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![0u8; len]).unwrap();
}

fn request(width: f32, height: f32) -> TileRequest {
    TileRequest { focus: 0, width, height, depth: 3, filter: String::new() }
}

fn named<'a>(map: &'a TileMap, name: &str) -> Option<&'a Tile> {
    map.tiles.iter().find(|t| t.name == name)
}

/// `a/b/c/d.bin` 4000 byte, `a/b/e.bin` 3000, `a/f.jpg` 2000, `g/h.txt` 1000, `i.jpg` 500.
fn nested() -> TempDir {
    let d = tempdir().unwrap();
    write(d.path().join(r"a\b\c\d.bin"), 4000);
    write(d.path().join(r"a\b\e.bin"), 3000);
    write(d.path().join(r"a\f.jpg"), 2000);
    write(d.path().join(r"g\h.txt"), 1000);
    write(d.path().join("i.jpg"), 500);
    d
}

/// Each child tile fits within its parent folder tile, and parents come first.
fn assert_nested(space: &Space, map: &TileMap, width: f32, height: f32) {
    const SLACK: f32 = 0.01;
    for (i, tile) in map.tiles.iter().enumerate() {
        assert!(tile.x >= -SLACK && tile.y >= -SLACK, "{tile:?}");
        assert!(tile.x + tile.w <= width + SLACK && tile.y + tile.h <= height + SLACK, "{tile:?}");
        let parent = match tile.kind {
            TileKind::Rest | TileKind::Free => tile.id,
            TileKind::File | TileKind::Folder => {
                space.find(space.path_of(tile.id).unwrap().parent().unwrap()).unwrap()
            }
        };
        if parent == map.focus.id {
            assert_eq!(tile.depth, 1, "{tile:?}");
            continue;
        }
        let outer = map.tiles[..i]
            .iter()
            .find(|t| t.kind == TileKind::Folder && t.id == parent)
            .unwrap_or_else(|| panic!("ô cha phải đứng trước {tile:?}"));
        assert_eq!(tile.depth, outer.depth + 1, "{tile:?}");
        assert!(tile.x >= outer.x - SLACK && tile.y >= outer.y - SLACK, "{tile:?} ngoài {outer:?}");
        assert!(
            tile.x + tile.w <= outer.x + outer.w + SLACK && tile.y + tile.h <= outer.y + outer.h + SLACK,
            "{tile:?} ngoài {outer:?}"
        );
    }
}

#[test]
fn children_stay_inside_parents() {
    let d = nested();
    let space = scan(d.path());
    let map = space.tiles(&request(800.0, 600.0)).unwrap();
    assert_eq!((map.focus.id, map.focus.size, map.focus.files), (0, 10500, 5));
    assert!(map.version > 0);
    assert_nested(&space, &map, 800.0, 600.0);

    // Three levels: `d.bin` at level 4 is not shown yet.
    let names: Vec<&str> = map.tiles.iter().map(|t| t.name.as_str()).collect();
    for name in ["a", "g", "i.jpg", "b", "f.jpg", "h.txt", "c", "e.bin"] {
        assert!(names.contains(&name), "thiếu {name} trong {names:?}");
    }
    assert!(!names.contains(&"d.bin"), "{names:?}");

    let a = named(&map, "a").unwrap();
    assert_eq!((a.kind, a.size, a.files, a.depth, a.ext.as_str()), (TileKind::Folder, 9000, 3, 1, ""));
    let f = named(&map, "f.jpg").unwrap();
    assert_eq!((f.kind, f.size, f.files, f.depth, f.ext.as_str()), (TileKind::File, 2000, 1, 2, "jpg"));
    // Top-level tile areas are proportional to size.
    assert!((a.w * a.h - 800.0 * 600.0 * 9000.0 / 10500.0).abs() < 1.0, "{a:?}");
    // Large folders reserve 18 px for the label and 2 px for padding.
    for child in map.tiles.iter().filter(|t| t.name == "b" || t.name == "f.jpg") {
        assert!(child.y >= a.y + 18.0 - 0.01 && child.x >= a.x + 2.0 - 0.01, "{child:?} trong {a:?}");
    }
}

#[test]
fn depth_is_kept_between_one_and_eight() {
    let d = tempdir().unwrap();
    write(d.path().join(r"1\2\3\4\5\6\7\8\9\10\f"), 1000);
    let space = scan(d.path());
    let deepest = |depth: u8| {
        let map = space.tiles(&TileRequest { depth, ..request(2000.0, 2000.0) }).unwrap();
        map.tiles.iter().map(|t| t.depth).max().unwrap()
    };
    assert_eq!((deepest(0), deepest(2), deepest(255)), (1, 2, 8));
}

#[test]
fn small_items_are_grouped() {
    let d = tempdir().unwrap();
    write(d.path().join("big.bin"), 1 << 20);
    for i in 0..5000 {
        write(d.path().join(format!("{i}.txt")), 1);
    }
    let space = scan(d.path());
    let map = space.tiles(&request(800.0, 600.0)).unwrap();
    let rest: Vec<&Tile> = map.tiles.iter().filter(|t| t.kind == TileKind::Rest).collect();
    assert_eq!(rest.len(), 1);
    let files = map.tiles.iter().filter(|t| t.kind == TileKind::File).count() as u64;
    assert_eq!(files + rest[0].files, 5001);
    assert_eq!((rest[0].id, rest[0].size, rest[0].depth), (0, 5000, 1));
    assert_eq!(rest[0].name, "5000 mục nhỏ");
}

#[test]
fn zero_byte_folder_has_no_tiles() {
    let d = tempdir().unwrap();
    write(d.path().join("a"), 0);
    write(d.path().join(r"b\c"), 0);
    let space = scan(d.path());
    let map = space.tiles(&request(800.0, 600.0)).unwrap();
    assert!(map.tiles.is_empty(), "{:?}", map.tiles);
    assert_eq!((map.focus.size, map.focus.files), (0, 2));

    let d = nested();
    let space = scan(d.path());
    for (width, height) in [(0.0, 0.0), (800.0, 0.0), (-5.0, 600.0), (f32::NAN, 600.0), (f32::INFINITY, 600.0)] {
        let map = space.tiles(&request(width, height)).unwrap();
        assert!(map.tiles.is_empty(), "{width}x{height}: {:?}", map.tiles);
    }
}

#[test]
fn filter_keeps_only_matching_sizes() {
    let d = nested();
    let space = scan(d.path());
    let filtered = TileRequest { filter: "*.jpg".into(), ..request(800.0, 600.0) };
    let map = space.tiles(&filtered).unwrap();
    assert_eq!((map.focus.size, map.focus.files), (2500, 2));
    assert_nested(&space, &map, 800.0, 600.0);
    let mut names: Vec<&str> = map.tiles.iter().map(|t| t.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["a", "f.jpg", "i.jpg"]);
    let a = named(&map, "a").unwrap();
    assert_eq!((a.size, a.files), (2000, 1));

    // Rooted at a subfolder: only lay out what is beneath it.
    let focus = space.find(&d.path().join("a")).unwrap();
    let inside = space.tiles(&TileRequest { focus, ..filtered }).unwrap();
    assert_eq!((inside.focus.id, inside.focus.size, inside.focus.files), (focus, 2000, 1));
    assert_eq!(inside.tiles.len(), 1);

    // Filtering does not mutate the tree.
    assert_eq!(space.tiles(&request(800.0, 600.0)).unwrap().focus.size, 10500);
    assert_eq!(space.row(focus).unwrap().size, 9000);
}

#[test]
fn never_more_than_4000_tiles() {
    let d = tempdir().unwrap();
    for i in 0..20_000 {
        fs::File::create(d.path().join(i.to_string())).unwrap().set_len(10).unwrap();
    }
    let space = scan(d.path());
    let map = space.tiles(&request(4000.0, 3000.0)).unwrap();
    assert_eq!(map.tiles.len(), 4000);
    let rest = map.tiles.iter().find(|t| t.kind == TileKind::Rest).unwrap();
    assert_eq!((rest.files, rest.size), (16_001, 160_010));
}

#[test]
fn bad_filter_is_invalid() {
    let d = nested();
    let space = scan(d.path());
    let error = space.tiles(&TileRequest { filter: ">abc".into(), ..request(800.0, 600.0) }).unwrap_err();
    assert_eq!(error.code, ErrorCode::Invalid);
}

#[test]
fn unknown_focus_is_not_found() {
    let d = nested();
    let space = scan(d.path());
    let error = space.tiles(&TileRequest { focus: u32::MAX, ..request(800.0, 600.0) }).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn request_and_map_use_camel_case() {
    let request: TileRequest =
        serde_json::from_str(r#"{"focus":0,"width":100.5,"height":50,"depth":2,"filter":""}"#).unwrap();
    assert_eq!((request.width, request.height, request.depth), (100.5, 50.0, 2));
    let d = nested();
    let json = serde_json::to_value(scan(d.path()).tiles(&request).unwrap()).unwrap();
    assert!(json["focus"]["modifiedMs"].is_i64(), "{json}");
    assert_eq!(json["tiles"][0]["kind"], "folder");
}

fn overlaps(a: &Tile, b: &Tile) -> bool {
    let across = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let down = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    across > 0.01 && down > 0.01
}

#[test]
fn unreadable_folder_keeps_a_tile_without_counting() {
    let d = tempdir().unwrap();
    write(d.path().join("big.bin"), 1 << 20);
    write(d.path().join(r"kin\bi-mat"), 100);
    let _denied = common::Denied::new(d.path().join("kin"));
    let space = scan(d.path());

    let map = space.tiles(&request(800.0, 600.0)).unwrap();
    assert_eq!((map.focus.size, map.focus.files), (1 << 20, 1));
    let kin = named(&map, "kin").expect("thư mục không đọc được phải có ô");
    assert_eq!((kin.kind, kin.size, kin.files, kin.unreadable), (TileKind::Folder, 0, 0, true));
    assert!(kin.w >= 12.0 && kin.h >= 12.0, "quá nhỏ để thấy: {kin:?}");
    assert!(kin.w * kin.h < 800.0 * 600.0 * 0.03, "quá to: {kin:?}");
    let big = named(&map, "big.bin").unwrap();
    assert!(!overlaps(kin, big), "{kin:?} chồng {big:?}");
    assert_eq!(map.tiles.len(), 2);
    assert_nested(&space, &map, 800.0, 600.0);

    // This tile is omitted while filtering.
    for filter in ["*", "*.bin", ">0b"] {
        let map = space.tiles(&TileRequest { filter: filter.into(), ..request(800.0, 600.0) }).unwrap();
        assert!(named(&map, "kin").is_none(), "{filter}: {:?}", map.tiles);
    }
}

#[test]
fn folder_of_only_unreadable_folders_still_shows_them() {
    let d = tempdir().unwrap();
    fs::create_dir_all(d.path().join(r"p\kin")).unwrap();
    fs::create_dir_all(d.path().join("rong")).unwrap();
    let _denied = common::Denied::new(d.path().join(r"p\kin"));
    let space = scan(d.path());

    let map = space.tiles(&request(800.0, 600.0)).unwrap();
    let names: Vec<&str> = map.tiles.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["p", "kin"]);
    assert_eq!((map.tiles[0].size, map.tiles[0].unreadable), (0, false));
    assert_eq!((map.tiles[1].size, map.tiles[1].unreadable), (0, true));
    assert_eq!(map.focus.size, 0);
    assert_nested(&space, &map, 800.0, 600.0);

    let focus = space.find(&d.path().join("p")).unwrap();
    let inside = space.tiles(&TileRequest { focus, ..request(800.0, 600.0) }).unwrap();
    assert_eq!(inside.tiles.len(), 1);
    let kin = &inside.tiles[0];
    assert_eq!((kin.name.as_str(), kin.w, kin.h), ("kin", 800.0, 600.0));
}
