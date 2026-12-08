//! Explicit, time-bounded Wi-Fi Direct experiment. Never changes physical NICs,
//! routing, ICS settings or the production Hosted Network configuration.
use blackoutnet::{network, settings};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Devices::WiFiDirect::*,
    Foundation::TypedEventHandler,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

type Result<T> = std::result::Result<T, String>;
fn fail(e: impl std::fmt::Display) -> String {
    e.to_string()
}
struct Session {
    publisher: WiFiDirectAdvertisementPublisher,
    listener: Option<WiFiDirectConnectionListener>,
    status_token: i64,
    connection_token: i64,
    devices: Vec<WiFiDirectDevice>,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.publisher.Stop();
        if let Some(listener) = &self.listener {
            let _ = listener.RemoveConnectionRequested(self.connection_token);
        }
        let _ = self.publisher.RemoveStatusChanged(self.status_token);
        for device in &self.devices {
            let _ = device.Close();
        }
    }
}
fn write(path: &std::path::Path, value: &Value) -> Result<()> {
    std::fs::write(path, serde_json::to_vec_pretty(value).map_err(fail)?).map_err(fail)
}
fn run(folder: &std::path::Path, seconds: u64) -> Result<Value> {
    let before = network::diagnose()?;
    if before.state == 2 {
        return Err(
            "Сначала остановите работающую точку доступа. Проба не останавливает чужую сеть."
                .into(),
        );
    }
    let protected: Vec<_> = before
        .adapters
        .iter()
        .filter(|a| a.connected)
        .map(|a| a.id.clone())
        .collect();
    let (_, password) = settings::load()?;
    if password.is_empty() {
        return Err("Запускайте пробу рядом с BlackoutNet.exe и его каталогом data: нужен сохранённый пароль сети.".into());
    }
    let ssid = "BlackoutNet-Direct";
    network::validate_credentials(ssid, &password)?;
    // The QR contains credentials; it stays in the private experiment folder,
    // never in the report or a distributable archive.
    let code =
        qrcode::QrCode::new(settings::qr_payload(ssid, &password).as_bytes()).map_err(fail)?;
    let size = code.width();
    let mut squares = String::new();
    for y in 0..size {
        for x in 0..size {
            if code[(x, y)] == qrcode::Color::Dark {
                squares.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\"/>",
                    x + 4,
                    y + 4
                ));
            }
        }
    }
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"400\" viewBox=\"0 0 {0} {0}\"><rect width=\"100%\" height=\"100%\" fill=\"white\"/><g fill=\"black\">{squares}</g></svg>",
        size + 8
    );
    std::fs::write(folder.join("connection.svg"), svg).map_err(fail)?;
    let publisher = WiFiDirectAdvertisementPublisher::new().map_err(fail)?;
    let (status_tx, status_rx) = mpsc::channel();
    let status_token = publisher
        .StatusChanged(&TypedEventHandler::<
            WiFiDirectAdvertisementPublisher,
            WiFiDirectAdvertisementPublisherStatusChangedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                let _ = status_tx.send((args.Status()?.0, args.Error()?.0));
            }
            Ok(())
        }))
        .map_err(fail)?;
    let (request_tx, request_rx) = mpsc::channel::<WiFiDirectConnectionRequest>();
    let mut session = Session {
        publisher,
        listener: None,
        status_token,
        connection_token: 0,
        devices: vec![],
    };
    let advertisement = session.publisher.Advertisement().map_err(fail)?;
    advertisement
        .SetIsAutonomousGroupOwnerEnabled(true)
        .map_err(fail)?;
    let legacy = advertisement.LegacySettings().map_err(fail)?;
    legacy.SetIsEnabled(true).map_err(fail)?;
    legacy.SetSsid(&HSTRING::from(ssid)).map_err(fail)?;
    legacy
        .Passphrase()
        .map_err(fail)?
        .SetPassword(&HSTRING::from(password))
        .map_err(fail)?;
    session.publisher.Start().map_err(fail)?;
    let start = Instant::now();
    let mut report = json!({"ssid":ssid,"phase":"starting","seconds":seconds,"protected_interfaces":protected,"peers":[],"events":[],"settings_changed":false,"physical_adapters_changed":false});
    while start.elapsed().as_secs() < seconds && !folder.join("stop").exists() {
        for (status, error) in status_rx.try_iter() {
            report["publisher_status"] = json!(status);
            report["publisher_error"] = json!(error);
            report["events"]
                .as_array_mut()
                .unwrap()
                .push(json!({"second":start.elapsed().as_secs(),"status":status,"error":error}));
            if status == WiFiDirectAdvertisementPublisherStatus::Aborted.0 {
                report["phase"] = json!("aborted");
                drop(session);
                return Ok(report);
            }
            if status == WiFiDirectAdvertisementPublisherStatus::Started.0 {
                report["phase"] = json!("running");
                if session.listener.is_none() {
                    let listener = WiFiDirectConnectionListener::new().map_err(fail)?;
                    let tx = request_tx.clone();
                    session.connection_token = listener
                        .ConnectionRequested(&TypedEventHandler::<
                            WiFiDirectConnectionListener,
                            WiFiDirectConnectionRequestedEventArgs,
                        >::new(move |_, args| {
                            if let Some(args) = args.as_ref() {
                                let _ = tx.send(args.GetConnectionRequest()?);
                            }
                            Ok(())
                        }))
                        .map_err(fail)?;
                    session.listener = Some(listener);
                }
            }
            if status == WiFiDirectAdvertisementPublisherStatus::Stopped.0 {
                report["phase"] = json!("stopped_by_windows");
                drop(session);
                return Ok(report);
            }
        }
        for request in request_rx.try_iter() {
            let accepted = (|| -> Result<WiFiDirectDevice> {
                let id = request
                    .DeviceInformation()
                    .map_err(fail)?
                    .Id()
                    .map_err(fail)?;
                let operation = WiFiDirectDevice::FromIdAsync(&id).map_err(fail)?;
                let wait = Instant::now();
                while operation.Status().map_err(fail)?.0 == 0 {
                    if wait.elapsed().as_secs() >= 15
                        || start.elapsed().as_secs() >= seconds
                        || folder.join("stop").exists()
                    {
                        let _ = operation.Cancel();
                        return Err("Истекло время принятия подключения.".into());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                operation.GetResults().map_err(fail)
            })();
            let _ = request.Close();
            match accepted {
                Ok(device) => session.devices.push(device),
                Err(error) => {
                    report["last_connection_error"] = json!(error);
                }
            }
        }
        let mut peers = vec![];
        session.devices.retain(|device| {
            if device.ConnectionStatus().ok() != Some(WiFiDirectConnectionStatus::Connected) {
                let _ = device.Close();
                return false;
            }
            if let Ok(pairs) = device.GetConnectionEndpointPairs() {
                for pair in pairs {
                    let local = pair
                        .LocalHostName()
                        .and_then(|h| h.DisplayName())
                        .map(|s| s.to_string())
                        .ok();
                    let remote = pair
                        .RemoteHostName()
                        .and_then(|h| h.DisplayName())
                        .map(|s| s.to_string())
                        .ok();
                    peers.push(json!({"local_ip":local,"remote_ip":remote}));
                }
            }
            true
        });
        report["peers"] = json!(peers);
        if !peers.is_empty() {
            report["client_connected"] = json!(true);
            report["last_connected_peers"] = json!(peers);
        }
        if let Ok(now) = network::diagnose() {
            let preserved = protected
                .iter()
                .all(|id| now.adapters.iter().any(|a| &a.id == id && a.connected));
            report["primary_connection_preserved"] = json!(preserved);
            if !preserved {
                report["phase"] = json!("stopped_to_preserve_primary_connection");
                drop(session);
                return Ok(report);
            }
        }
        report["elapsed_seconds"] = json!(start.elapsed().as_secs());
        write(&folder.join("status.json"), &report)?;
        if start.elapsed().as_secs() > 20 && report["phase"] == "starting" {
            report["phase"] = json!("start_timeout");
            drop(session);
            return Ok(report);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    report["phase"] = json!("stopped");
    report["stop_reason"] = json!(if folder.join("stop").exists() {
        "requested"
    } else {
        "timer"
    });
    drop(session);
    Ok(report)
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("Usage: wifi-direct-probe.exe OUTPUT_DIRECTORY SECONDS(30..900)");
        std::process::exit(2);
    }
    let folder = PathBuf::from(&args[1]);
    let seconds = args[2]
        .parse::<u64>()
        .ok()
        .filter(|s| (30..=900).contains(s))
        .unwrap_or(60);
    if folder.exists() {
        eprintln!("Use a new experiment directory.");
        std::process::exit(2);
    }
    if let Err(error) = std::fs::create_dir_all(&folder) {
        eprintln!("{error}");
        std::process::exit(1);
    }
    let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let result = match &initialized {
        Ok(()) => run(&folder, seconds),
        Err(error) => Err(error.to_string()),
    };
    let report = result.unwrap_or_else(|error| json!({"phase":"failed","error":error}));
    let _ = write(&folder.join("status.json"), &report);
    if initialized.is_ok() {
        unsafe {
            RoUninitialize();
        }
    }
    println!("{}", report);
}
