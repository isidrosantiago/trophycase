//! Puts the name and version into the DLL, as Explorer shows them under
//! Properties, Details. The version is from Cargo.toml.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut res = winresource::WindowsResource::new();
    res.set("ProductName", "Trophycase")
        .set("FileDescription", "Achievement tracker for GTA VI on VODKA")
        .set("CompanyName", "Trophycase contributors")
        .set("LegalCopyright", "Trophycase contributors, GPL-3.0-or-later")
        .set("InternalName", "trophycase")
        .set("OriginalFilename", "trophycase.dll")
        // US English, Unicode; 2: a DLL.
        .set_language(0x0409)
        .set_version_info(winresource::VersionInfo::FILETYPE, 2);
    res.compile().expect("the version details could not be compiled");
}
