//! Phục vụ file của extension ở `http://sfe-ext.localhost/<id>/<file>`, kèm CSP cắt mạng.

use std::path::{Path, PathBuf};

use percent_encoding::percent_decode_str;
use sfe_core::extension::ExtensionStore;
use tauri::http::{Response, StatusCode, header};

pub const CSP: &str = "default-src 'none'; script-src http://sfe-ext.localhost 'wasm-unsafe-eval'; \
style-src http://sfe-ext.localhost 'unsafe-inline'; img-src http://sfe-ext.localhost blob: data:; media-src blob:; \
font-src http://sfe-ext.localhost; connect-src 'none'; form-action 'none'; base-uri 'none'";

/// Thư mục extension có sẵn: cạnh file chạy, hoặc trong mã nguồn khi chạy bản build tại chỗ.
pub fn builtin_dir(exe: &Path) -> PathBuf {
    let beside = exe.with_file_name("extensions");
    if beside.is_dir() { beside } else { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../extensions")) }
}

pub fn respond(store: &ExtensionStore, path: &str) -> Response<Vec<u8>> {
    let asset = percent_decode_str(path.trim_start_matches('/'))
        .decode_utf8()
        .ok()
        .and_then(|path| path.split_once('/').and_then(|(id, rel)| store.asset(id, rel).ok()));
    let (status, mime, body) = match asset {
        Some(asset) => (StatusCode::OK, asset.mime, asset.bytes),
        None => (StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_SECURITY_POLICY, CSP)
        .body(body)
        .expect("tiêu đề phản hồi là hằng số hợp lệ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn store() -> (tempfile::TempDir, ExtensionStore) {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("builtin").join("text");
        fs::create_dir_all(&dir).unwrap();
        let manifest = r#"{"api":1,"id":"text","name":"T","version":"1","entry":"index.html","extensions":["txt"],"maxBytes":10}"#;
        fs::write(dir.join("manifest.json"), manifest).unwrap();
        fs::write(dir.join("index.html"), "<p>ok</p>").unwrap();
        fs::write(dir.join("a b.js"), "1").unwrap();
        fs::write(d.path().join("builtin").join("secret.txt"), "s").unwrap();
        let store = ExtensionStore::load(&d.path().join("builtin"), &d.path().join("user"));
        (d, store)
    }

    fn header_of<'a>(r: &'a Response<Vec<u8>>, name: &str) -> &'a str {
        r.headers().get(name).map_or("", |v| v.to_str().unwrap())
    }

    #[test]
    fn serves_a_file_with_the_lockdown_headers() {
        let (_d, store) = store();
        let r = respond(&store, "/text/index.html");
        assert_eq!((r.status(), r.body().as_slice()), (StatusCode::OK, &b"<p>ok</p>"[..]));
        assert_eq!(header_of(&r, "content-type"), "text/html; charset=utf-8");
        assert_eq!(header_of(&r, "x-content-type-options"), "nosniff");
        assert_eq!(header_of(&r, "access-control-allow-origin"), "*");
        assert!(header_of(&r, "content-security-policy").contains("connect-src 'none'"));
    }

    #[test]
    fn percent_encoded_names_work_but_cannot_escape() {
        let (_d, store) = store();
        assert_eq!(respond(&store, "/text/a%20b.js").status(), StatusCode::OK);
        for path in ["/text/../secret.txt", "/text/%2e%2e/secret.txt", "/text/..%5csecret.txt", "/text", "/", "/text/%ff"] {
            let r = respond(&store, path);
            assert_eq!(r.status(), StatusCode::NOT_FOUND, "{path}");
            assert!(header_of(&r, "content-security-policy").contains("default-src 'none'"));
        }
    }
}
