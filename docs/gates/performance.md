# Performance measurements outside the gates (VIEW-20)

Measured 2026-12-28, release build, i7-13700 (24 threads), Windows 11. Sample image: 4000 x 3000 JPEG.

| Measurement | Before | After |
|---|---|---|
| Main thread blocked when opening `\\máy-không-có\...` | 2,660 ms | 6 ms |
| Same as above, unresponsive IP address | 21,033 ms (core measured separately) | 12 ms |
| `rows` command while decoding 60 images | 812 ms | 3 ms |
| Decoding 60 thumbnails, size 256 | 1,430 ms | 637 ms |
| 28 Large icons tiles fully rendered, fresh folder | 805 ms | 448 ms |
| Opening a folder inside a 20,000-item ZIP | 98 ms | 22 ms |
| Sorting 100,000 items by Authors | 777 ms | 56 ms |

RAM right after decoding images with 4 decoder processes: 208 MB. `gate-scroll` unchanged: first row 20 ms, p95 16.8 ms, idle RAM 239 MB.

The last two rows of the table are re-measured with `cargo test -p sfe-core --release --test perf -- --ignored`.

## Re-running the gates after VIEW-20 (2026-12-29)

Same machine, release build of `main` (`5aa073f`), run sequentially.

| Gate | Measurement | Budget | Result |
|---|---|---|---|
| `gate-menu` | Right after launching app | 50 ms | 31 ms |
| `gate-menu` | Subsequent runs, median / worst | 50 ms | 32 / 33 ms |
| `gate-search` | First result, 100,000-file folder | 300 ms | 127 ms |
| `gate-search` | Idle RAM 5 minutes after leaving search | 300 MB | 176 MB |
| `gate-space` | First tile, 100,000-file folder | 500 ms | 95 ms |
| `gate-space` | Idle RAM 5 minutes after leaving Space map | 300 MB | 161 MB |

## Compared with File Explorer (2026-12-29)

`node scripts/bench-explorer.mjs`, 7 runs. Methodology and how to read the numbers: [README](../../README.md#compared-with-file-explorer).

| Task | This app | File Explorer | Result |
|---|---|---|---|
| Open a new window, 5,000-file folder | **609 ms** (556–623) | 673 ms (638–694) | Slightly faster |
| Open a 5,000-file folder | 227 ms (208–258) | **187 ms** (158–271) | File Explorer slightly faster |
| Open a 100,000-file folder | **242 ms** (224–284) | 923 ms (774–1,016) | 3.8x faster |
| Reverse name sort, 100,000 files | **119 ms** (99–124) | 466 ms (409–485) | 3.9x faster |
| Find 1 file in 100,000 files, unindexed | **98 ms** (91–128) | 2,704 ms (2,096–2,727) | 27x faster |
| Open a 20,000-item ZIP, first time | **266 ms** (184–291) | 1,703 ms (1,350–1,851) | 6.4x faster |
| Reopen that ZIP | 264 ms (198–292) | **184 ms** (168–205) | File Explorer faster |
| RAM while 100,000 files are open (1 run) | 194 MB, 10 processes | **162 MB**, 1 process | File Explorer lighter |

## Cleanup and performance tools (2026-12-30)

Same machine, release build of `feat/don-dep-va-hieu-nang`. `gate-space` ran before a last change that only shortens very long extension lists.

| Check | Measurement | Budget | Result |
|---|---|---|---|
| `gate-space` | First tile, 100,000-file folder | 500 ms | 75 ms |
| `gate-space` | Idle RAM 5 minutes after leaving Space map | 300 MB | 145 MB |
| `check-tools` | Listing 165 installed apps | none | 2.4 s, of which up to 2 s measures folders without a declared size |
| `check-tools` | Free up space on C:, eight kinds | none | 10.6 s |
| `check-tools` | Sample app: listed, unlisted, listed again, SavvyFolder closed | efficiency mode on, off, on, off | as expected |
