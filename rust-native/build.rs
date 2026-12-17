fn main() {
    println!("cargo:rerun-if-changed=../SiR_SM_Circle.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        // Icon resource ordinal 1 is also used for the tray icon at runtime.
        resource.set_icon_with_id("../SiR_SM_Circle.ico", "1");
        resource.set("ProductName", "SiR System Monitor Native");
        resource.set("FileDescription", "SiR System Monitor");
        resource.set("CompanyName", "SiR_KaMiKaZeE");
        resource.set("LegalCopyright", "SiR_KaMiKaZeE. Licensed under GPL-3.0.");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=Unable to embed Windows resources: {error}");
        }
    }
}
