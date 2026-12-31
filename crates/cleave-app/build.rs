// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds the Cleave icon and version metadata in the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/cleave.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../assets/cleave.ico");
        resource.set("ProductName", "Cleave");
        resource.set("FileDescription", "Cleave — visual diff and merge");
        resource.set(
            "LegalCopyright",
            "GPL-3.0-or-later · Abhishek razy, DeepSeek",
        );
        if let Err(error) = resource.compile() {
            println!("cargo:warning=Windows icon resource was not embedded: {error}");
        }
    }
}
