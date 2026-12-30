// Embed VCRUNTIME140.dll into the .exe, just like `tauri_build` does for the app: machines
// without Visual C++ installed lack this DLL.
fn main() {
    static_vcruntime::metabuild();
    // File name and version in Properties, matching the main app. The signing service requires every
    // .exe to declare the same metadata.
    let mut resource = winresource::WindowsResource::new();
    resource.set("ProductName", "SavvyFolder").set("FileDescription", "SavvyFolder Windows Shell host");
    resource.compile().expect("ghi được thông tin phiên bản vào file .exe");
}
