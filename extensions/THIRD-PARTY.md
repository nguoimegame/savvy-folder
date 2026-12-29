# Thư viện chép sẵn / Bundled third-party code

Khung xem file không có mạng, nên thư viện được chép vào `vendor/` của từng trình xem. Mỗi thư viện giữ giấy phép riêng, nằm cạnh nó trong `*.LICENSE.txt`.

Viewers run without network access, so their libraries are copied into each `vendor/` folder. Each library keeps its own license, stored next to it in `*.LICENSE.txt`.

| File | Thư viện / Library | Giấy phép / License | Mã nguồn / Source |
|---|---|---|---|
| `savvy-3d/vendor/three.js` | three.js | MIT | https://github.com/mrdoob/three.js |
| `savvy-code/vendor/*.min.js` | Highlight.js | BSD-3-Clause | https://github.com/highlightjs/highlight.js |
| `savvy-email/vendor/postal-mime.js` | postal-mime | MIT-0 | https://github.com/postalsys/postal-mime |
| `savvy-markdown/vendor/marked.esm.js` | marked | MIT | https://github.com/markedjs/marked |
| `savvy-photo/vendor/libheif.js` | libheif-js, gồm / includes libheif, libde265 | LGPL-3.0 | https://github.com/catdad-experiments/libheif-js, https://github.com/strukturag/libheif, https://github.com/strukturag/libde265 |
| `savvy-photo/vendor/utif.js` | utif2, gồm / includes pako | MIT; pako: MIT AND Zlib | https://github.com/photopea/UTIF.js, https://github.com/nodeca/pako |
| `savvy-sqlite/vendor/sql.js` | sql.js, gồm / includes SQLite | MIT; SQLite: public domain | https://github.com/sql-js/sql.js |

Phiên bản đúng nằm ở `ui/package-lock.json`. Đổi phiên bản xong thì chạy `node scripts/vendor-viewers.mjs` để chép lại cả thư viện và giấy phép. Bản LGPL-3.0 bổ sung cho GPL-3.0, xem [LICENSE](../LICENSE).

Exact versions are in `ui/package-lock.json`. After changing one, run `node scripts/vendor-viewers.mjs` to copy the libraries and licenses again. LGPL-3.0 supplements GPL-3.0, see [LICENSE](../LICENSE).
