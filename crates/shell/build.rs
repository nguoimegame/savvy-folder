// Nhúng VCRUNTIME140.dll vào file .exe, giống `tauri_build` làm cho app: máy không cài Visual C++ thì không có file này.
fn main() {
    static_vcruntime::metabuild();
}
