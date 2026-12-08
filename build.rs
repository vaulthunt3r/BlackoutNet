fn main() {
    for path in ["icons/icon.ico","icons/icon.png","icons/tray.png"] {println!("cargo:rerun-if-changed={path}");}
    #[cfg(feature = "desktop")]
    tauri_build::build();
}
