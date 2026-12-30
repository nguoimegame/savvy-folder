# Bundled third-party code

Viewers run without network access, so their libraries are copied into each `vendor/` folder. Each library keeps its own license, stored next to it in `*.LICENSE.txt`.

| File | Library | License | Source |
|---|---|---|---|
| `savvy-3d/vendor/three.js` | three.js | MIT | https://github.com/mrdoob/three.js |
| `savvy-code/vendor/*.min.js` | Highlight.js | BSD-3-Clause | https://github.com/highlightjs/highlight.js |
| `savvy-email/vendor/postal-mime.js` | postal-mime | MIT-0 | https://github.com/postalsys/postal-mime |
| `savvy-markdown/vendor/marked.esm.js` | marked | MIT | https://github.com/markedjs/marked |
| `savvy-photo/vendor/libheif.js` | libheif-js, includes libheif, libde265 | LGPL-3.0 | https://github.com/catdad-experiments/libheif-js, https://github.com/strukturag/libheif, https://github.com/strukturag/libde265 |
| `savvy-photo/vendor/utif.js` | utif2, includes pako | MIT; pako: MIT AND Zlib | https://github.com/photopea/UTIF.js, https://github.com/nodeca/pako |
| `savvy-sqlite/vendor/sql.js` | sql.js, includes SQLite | MIT; SQLite: public domain | https://github.com/sql-js/sql.js |

Exact versions are in `ui/package-lock.json`. After changing one, run `node scripts/vendor-viewers.mjs` to copy the libraries and licenses again. LGPL-3.0 supplements GPL-3.0, see [LICENSE](../LICENSE).
