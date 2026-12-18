fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Game Focus Dimmer")
            .set("FileDescription", "Game Focus Dimmer")
            .set_icon("app.ico");
        for (file, id) in [
            ("tray-watching.ico", "2"),
            ("tray-dimming.ico", "3"),
            ("tray-paused.ico", "4"),
        ] {
            res.set_icon_with_id(file, id);
            println!("cargo:rerun-if-changed={file}");
        }
        println!("cargo:rerun-if-changed=app.ico");
        res.compile().expect("Windows resource compilation failed");
    }
}
