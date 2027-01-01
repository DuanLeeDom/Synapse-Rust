//! Windows only: embed the official app icon and PE version info into `synapse.exe`
//! so it shows in Explorer, the Start menu, the taskbar and Alt-Tab.
//! On other targets this is a no-op (same convention as the Craft apps).

fn main() {
  println!("cargo:rerun-if-changed=build.rs");
  println!("cargo:rerun-if-changed=../../assets/app-icon/synapse.ico");
  if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
    windows::embed_resources();
  }
}

#[cfg(windows)]
mod windows {
  pub fn embed_resources() {
    let ico = concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../assets/app-icon/synapse.ico"
    );
    let mut res = winresource::WindowsResource::new();
    res
      .set_icon(ico)
      .set("ProductName", "Synapse")
      .set(
        "FileDescription",
        "Synapse media acquisition and processing tool",
      )
      .set(
        "LegalCopyright",
        "Copyright (c) 2026 Duan Lee. MIT License.",
      )
      .set("OriginalFilename", "synapse.exe")
      .set("InternalName", "synapse");
    if let Err(e) = res.compile() {
      panic!("failed to embed Windows icon/version resources: {e}");
    }
  }
}

#[cfg(not(windows))]
mod windows {
  pub fn embed_resources() {}
}
