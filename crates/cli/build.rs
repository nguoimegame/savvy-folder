// Nhúng VCRUNTIME140.dll vào file .exe, giống `tauri_build` làm cho app: máy không cài Visual C++ thì không có file này.
fn main() {
    static_vcruntime::metabuild();
    // Tên và phiên bản trong Properties của file, giống app chính. Dịch vụ ký số đòi mọi file .exe phải ghi giống nhau.
    let mut resource = winresource::WindowsResource::new();
    resource.set("ProductName", "SavvyFolder").set("FileDescription", "SavvyFolder command line and MCP server");
    resource.compile().expect("ghi được thông tin phiên bản vào file .exe");
}
