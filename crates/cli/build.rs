// Embed VCRUNTIME140.dll into the .exe, just as `tauri_build` does for the app: machines without
// Visual C++ installed lack this DLL.
fn main() {
    static_vcruntime::metabuild();
    // File name and version in Properties, matching the main app. Code signing requires identical
    // metadata across all .exe files.
    let mut resource = winresource::WindowsResource::new();
    resource.set("ProductName", "SavvyFolder").set("FileDescription", "SavvyFolder command line and MCP server");
    resource.compile().expect("ghi được thông tin phiên bản vào file .exe");
}
