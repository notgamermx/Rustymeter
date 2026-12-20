fn main() {
    let mut res = winresource::WindowsResource::new();
    let icon = std::path::Path::new("../../assets/SkinInstaller.ico");
    if icon.exists() {
        res.set_icon(icon.to_str().unwrap());
    }
    res.set("ProductName", "Rustymeter Skin Installer");
    res.set("FileDescription", "Rustymeter .rmskin Package Installer");
    res.set("CompanyName", "notgamermx");
    res.set("OriginalFilename", "SkinInstaller.exe");
    let _ = res.compile();
}
