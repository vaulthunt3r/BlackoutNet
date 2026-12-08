//! Hidden packaging smoke check: no controller, network engine, tray or notification registration.

struct Report(std::path::PathBuf);

#[tauri::command]
fn package_probe_result(app: tauri::AppHandle, report: tauri::State<'_, Report>, result: serde_json::Value) {
    let result = serde_json::json!({"page":result,"layout":blackoutnet::installation::current(),"network_operations":false});
    let saved = std::fs::write(&report.0, serde_json::to_vec_pretty(&result).unwrap());
    app.exit(i32::from(saved.is_err()));
}

pub fn run(path: &str) {
    let result = tauri::Builder::default()
        .manage(Report(path.into()))
        .invoke_handler(tauri::generate_handler![package_probe_result])
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let _ = webview.eval(r#"document.fonts.ready.then(() => setTimeout(() => window.__TAURI_INTERNALS__.invoke('package_probe_result', {result:{title:document.title,url:location.href,stylesheets:document.styleSheets.length,rendered:document.getElementById('root')?.childElementCount>0,font:getComputedStyle(document.body).fontFamily}}), 500));"#);
            }
        })
        .setup(|app| {
            tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .data_directory(blackoutnet::installation::current().webview_directory)
                .visible(false)
                .build()?;
            let app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(20));
                app.exit(3);
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    if result.is_err() { std::process::exit(2); }
}
