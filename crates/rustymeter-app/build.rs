fn main() {
    let mut res = winresource::WindowsResource::new();
    let icon = std::path::Path::new("../../assets/Rustymeter.ico");
    if icon.exists() {
        res.set_icon(icon.to_str().unwrap());
    }
    let manifest = std::path::Path::new("../../assets/Rustymeter.manifest");
    if manifest.exists() {
        res.set_manifest_file(manifest.to_str().unwrap());
    }
    res.set("ProductName", "Rustymeter");
    res.set("FileDescription", "Rustymeter Desktop Customization Tool");
    res.set("CompanyName", "notgamermx");
    res.set("OriginalFilename", "Rustymeter.exe");
    let _ = res.compile();
}
