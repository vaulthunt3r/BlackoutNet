use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::*,
    Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW},
};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub shortcuts: crate::shortcuts::Preferences,
    pub prepare_adapter: bool,
    pub network_mode: crate::network::Mode,
    pub offline_action: Option<crate::automation::Mode>,
    pub battery_action: Option<crate::automation::Mode>,
    pub notifications: crate::notifications::Preferences,
    pub minimize_to_tray: bool,
    pub sidebar_collapsed: bool,
    pub suggest_offline: bool,
    pub suggest_battery: bool,
    pub reduced_motion: bool,
    pub theme: String,
    pub pixel_palette: String,
    pub ssid: String,
    pub protected_password: Vec<u8>,
    pub adapter: String,
    pub adapter_selected: bool,
    pub nicknames: BTreeMap<String, String>,
    pub adapter_names: BTreeMap<String, String>,
    pub seconds: usize,
    pub megabytes: bool,
    pub sidebar: f32,
    pub clients: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            shortcuts: Default::default(),
            prepare_adapter: true,
            network_mode: crate::network::Mode::Hosted,
            offline_action: None,
            battery_action: None,
            notifications: Default::default(),
            minimize_to_tray: false,
            sidebar_collapsed: false,
            suggest_offline: true,
            suggest_battery: false,
            reduced_motion: false,
            theme: "system".into(),
            pixel_palette: "phosphor".into(),
            ssid: "BlackoutNet".into(),
            protected_password: vec![],
            adapter: String::new(),
            adapter_selected: false,
            nicknames: BTreeMap::new(),
            adapter_names: BTreeMap::new(),
            seconds: 60,
            megabytes: false,
            sidebar: 0.24,
            clients: 0.68,
        }
    }
}
impl Settings {
    pub fn startup_adapter(&self) -> &str {
        if self.network_mode == crate::network::Mode::WifiDirect && !self.adapter_selected { "" } else { &self.adapter }
    }
    pub fn valid_theme(theme: &str) -> bool {
        static THEMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        ["system", "pixel"].contains(&theme) || THEMES.get_or_init(|| {
            #[derive(Deserialize)]
            struct Theme { id: String }
            serde_json::from_str::<Vec<Theme>>(include_str!("../ui/themes.json"))
                .expect("The bundled theme catalog is valid").into_iter().map(|t| t.id).collect()
        }).iter().any(|id| id == theme)
    }
    pub fn valid_pixel_palette(palette: &str) -> bool {
        ["phosphor", "amber", "cyan"].contains(&palette)
    }
    pub fn normalize_appearance(&mut self) {
        if !Self::valid_pixel_palette(&self.pixel_palette) { self.pixel_palette = "phosphor".into(); }
        // Older builds saved the pixel style and its colors separately.
        if self.theme == "pixel" { self.theme = self.pixel_palette.clone(); }
        if !Self::valid_theme(&self.theme) { self.theme = "system".into(); }
    }
    pub fn offline_mode(&self) -> crate::automation::Mode {
        self.offline_action.unwrap_or(if self.suggest_offline {
            crate::automation::Mode::Ask
        } else {
            crate::automation::Mode::Off
        })
    }
    pub fn battery_mode(&self) -> crate::automation::Mode {
        self.battery_action.unwrap_or(if self.suggest_battery {
            crate::automation::Mode::Ask
        } else {
            crate::automation::Mode::Off
        })
    }
    pub fn automatic(&self) -> bool {
        self.offline_mode() == crate::automation::Mode::Auto
            || self.battery_mode() == crate::automation::Mode::Auto
    }
}
pub fn directory() -> PathBuf {
    crate::installation::current().data_directory
}
pub fn load() -> Result<(Settings, String), String> {
    let path = directory().join("settings.json");
    if !path.exists() {
        crate::telemetry::event("settings_missing",serde_json::json!({"path":path}));
        return Ok((Settings::default(), String::new()));
    }
    let data = std::fs::read(path).map_err(|e| format!("Reading settings: {e}"))?;
    let (s,key)=decode(&data)?;
    crate::telemetry::protect(&key);
    crate::telemetry::event("settings_loaded",serde_json::json!({"path":directory().join("settings.json"),"ssid":s.ssid,"adapter":s.adapter}));
    Ok((s,key))
}
fn decode(data:&[u8]) -> Result<(Settings,String),String> {
    let mut s: Settings =
        serde_json::from_slice(&data).map_err(|e| format!("Settings format: {e}"))?;
    s.sidebar = s.sidebar.clamp(0.18, 0.38);
    s.normalize_appearance();
    s.shortcuts = s.shortcuts.with_defaults();
    if s.shortcuts.validate().is_err() { s.shortcuts = Default::default(); }
    s.clients = s.clients.clamp(0.4, 0.8);
    if ![60, 300, 3600].contains(&s.seconds) {
        s.seconds = 60;
    }
    let key = if s.protected_password.is_empty() {
        String::new()
    } else {
        String::from_utf8(crypt(&s.protected_password, false)?)
            .map_err(|_| "Could not read the password.".to_string())?
    };
    Ok((s, key))
}
pub fn save(s: &Settings, password: &str) -> Result<(), String> {
    save_at(&directory(),s,password,true)
}
fn save_at(root:&std::path::Path,s:&Settings,password:&str,backup:bool)->Result<(),String>{
    use std::io::Write;
    crate::telemetry::protect(password);
    let mut saved = s.clone();
    saved.protected_password = if password.is_empty() {
        vec![]
    } else {
        crypt(password.as_bytes(), true)?
    };
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(format!("settings-{}.json.tmp",std::process::id()));
    let path = root.join("settings.json");
    let mut file=std::fs::File::create(&tmp).map_err(|e|e.to_string())?;
    file.write_all(&serde_json::to_vec_pretty(&saved).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    file.sync_all().map_err(|e|e.to_string())?;
    drop(file);
    // Preserve a readable previous configuration before replacing it.
    if backup {if let Ok(data)=std::fs::read(&path) {
        if serde_json::from_slice::<Settings>(&data).is_ok() {
            std::fs::write(root.join("settings.previous.json"),data).map_err(|e|format!("Backing up settings: {e}"))?;
        }
    }}
    let from: Vec<_> = tmp
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let to: Vec<_> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    crate::telemetry::event("settings_saved",serde_json::json!({"path":path,"ssid":s.ssid,"adapter":s.adapter}));
    Ok(())
}
#[derive(Clone,Serialize)]
pub struct Recovery {
    pub error:String,
    pub backup_available:bool,
    pub password_reset_available:bool,
}
pub fn recovery_info(error:String)->Recovery {recovery_at(&directory(),error)}
fn recovery_at(root:&std::path::Path,error:String)->Recovery {
    let backup_available=std::fs::read(root.join("settings.previous.json")).ok().is_some_and(|data|decode(&data).is_ok());
    let password_reset_available=std::fs::read(root.join("settings.json")).ok().is_some_and(|data|
        serde_json::from_slice::<Settings>(&data).is_ok() && decode(&data).is_err());
    Recovery{error,backup_available,password_reset_available}
}
pub fn recover(choice:&str)->Result<(Settings,String,PathBuf),String>{recover_at(&directory(),choice)}
fn recover_at(root:&std::path::Path,choice:&str)->Result<(Settings,String,PathBuf),String>{
    use std::io::Write;
    use rand::distr::{Alphanumeric,SampleString};
    let original=std::fs::read(root.join("settings.json")).map_err(|e|format!("Reading the original settings: {e}"))?;
    if decode(&original).is_ok(){return Err("The settings file changed and is now readable. Reopen BlackoutNet before restoring it.".into());}
    let (mut config,mut password)=match choice {
        "backup"=>decode(&std::fs::read(root.join("settings.previous.json")).map_err(|e|format!("Reading the backup: {e}"))?)?,
        "password"=>{
            let mut config:Settings=serde_json::from_slice(&original).map_err(|_|"The settings file is damaged; only backup recovery or reset is available.")?;
            config.protected_password.clear();
            decode(&serde_json::to_vec(&config).map_err(|e|e.to_string())?)?
        },
        "defaults"=>(Settings::default(),String::new()),
        _=>return Err("Unknown settings recovery option.".into()),
    };
    config.normalize_appearance();
    if password.is_empty(){password=Alphanumeric.sample_string(&mut rand::rng(),18);}
    // Preserve the exact original and the existing backup. Never overwrite either
    // with an unreadable configuration while performing recovery.
    let archive=root.join(format!("settings-recovery-{}-{:08x}.json",chrono::Utc::now().format("%Y%m%dT%H%M%S"),rand::random::<u32>()));
    let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(&archive).map_err(|e|e.to_string())?;
    file.write_all(&original).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;
    drop(file);
    save_at(root,&config,&password,false)?;
    Ok((config,password,archive))
}
fn crypt(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err(format!(
            "Windows password protection: {}",
            std::io::Error::last_os_error()
        ));
    }
    let value =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize).fill(0);
        LocalFree(output.pbData.cast());
    }
    Ok(value)
}
pub fn qr_payload(ssid: &str, password: &str) -> String {
    fn escape(s: &str) -> String {
        let mut out = String::new();
        for c in s.chars() {
            if matches!(c, '\\' | ';' | ',' | ':' | '"') {
                out.push('\\');
            }
            out.push(c);
        }
        out
    }
    format!("WIFI:T:WPA;S:{};P:{};;", escape(ssid), escape(password))
}
#[cfg(test)]
mod tests {
    struct TempSettings(PathBuf);
    impl TempSettings {fn new()->Self {let path=std::env::temp_dir().join(format!("blackoutnet-settings-test-{}-{:016x}",std::process::id(),rand::random::<u64>()));std::fs::create_dir(&path).unwrap();Self(path)}}
    impl Drop for TempSettings {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    #[test]
    fn corrupt_settings_restore_backup_without_overwriting_original_or_backup() {
        let root=TempSettings::new();let s=Settings{ssid:"Saved AP".into(),..Default::default()};
        save_at(&root.0,&s,"saved-password",true).unwrap();
        let good=std::fs::read(root.0.join("settings.json")).unwrap();
        std::fs::write(root.0.join("settings.previous.json"),&good).unwrap();
        let broken=b"{not valid JSON";
        std::fs::write(root.0.join("settings.json"),broken).unwrap();
        let info=recovery_at(&root.0,"damaged".into());assert!(info.backup_available);assert!(!info.password_reset_available);
        let (saved,password,archive)=recover_at(&root.0,"backup").unwrap();
        assert_eq!(saved.ssid,"Saved AP");assert_eq!(password,"saved-password");
        assert_eq!(std::fs::read(archive).unwrap(),broken);
        assert_eq!(std::fs::read(root.0.join("settings.previous.json")).unwrap(),good);
        assert_eq!(decode(&std::fs::read(root.0.join("settings.json")).unwrap()).unwrap().1,"saved-password");
        assert!(recover_at(&root.0,"defaults").is_err());
    }
    #[test]
    fn unreadable_password_can_be_replaced_without_losing_other_preferences() {
        let root=TempSettings::new();let mut s=Settings{ssid:"My AP".into(),protected_password:vec![1,2,3],..Default::default()};
        s.nicknames.insert("aa".into(),"Phone".into());s.theme="hacker".into();
        let original=serde_json::to_vec(&s).unwrap();std::fs::write(root.0.join("settings.json"),&original).unwrap();
        let info=recovery_at(&root.0,"DPAPI".into());assert!(!info.backup_available);assert!(info.password_reset_available);
        let (saved,password,archive)=recover_at(&root.0,"password").unwrap();
        assert_eq!(saved.ssid,"My AP");assert_eq!(saved.nicknames["aa"],"Phone");assert_eq!(saved.theme,"hacker");
        assert_eq!(password.len(),18);assert_eq!(std::fs::read(archive).unwrap(),original);
        assert_eq!(decode(&std::fs::read(root.0.join("settings.json")).unwrap()).unwrap().1,password);
    }
    #[test]
    fn reset_preserves_corrupt_original_and_rejects_unavailable_backup() {
        let root=TempSettings::new();let original=b"broken";std::fs::write(root.0.join("settings.json"),original).unwrap();
        assert!(recover_at(&root.0,"backup").is_err());assert!(recover_at(&root.0,"password").is_err());
        assert_eq!(std::fs::read(root.0.join("settings.json")).unwrap(),original);
        let (config,password,archive)=recover_at(&root.0,"defaults").unwrap();
        assert_eq!(config.ssid,"BlackoutNet");assert_eq!(password.len(),18);assert_eq!(std::fs::read(archive).unwrap(),original);
    }
    #[test]
    fn older_settings_keep_hosted_and_direct_choice_roundtrips() {
        let mut s: super::Settings = serde_json::from_str(r#"{"ssid":"Existing"}"#).unwrap();
        assert_eq!(s.network_mode, crate::network::Mode::Hosted);
        s.network_mode = crate::network::Mode::WifiDirect;
        let restored: super::Settings =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(restored.network_mode, crate::network::Mode::WifiDirect);
        assert_eq!(restored.ssid, "Existing");
    }
    use super::*;
    #[test]
    fn older_suggestion_preferences_never_enable_automatic_start() {
        let s: Settings =
            serde_json::from_str(r#"{"suggest_offline":false,"suggest_battery":true}"#).unwrap();
        assert_eq!(s.offline_mode(), crate::automation::Mode::Off);
        assert_eq!(s.battery_mode(), crate::automation::Mode::Ask);
        assert!(!s.automatic());
    }
    #[test]
    fn qr_escapes_credentials() {
        assert_eq!(
            qr_payload("a;b:c", "a\\\"b,123"),
            "WIFI:T:WPA;S:a\\;b\\:c;P:a\\\\\\\"b\\,123;;"
        );
    }
    #[test]
    fn dpapi_roundtrip() {
        let key = b"test secret 123";
        let encrypted = crypt(key, true).unwrap();
        assert_ne!(encrypted, key);
        assert_eq!(crypt(&encrypted, false).unwrap(), key);
    }
    #[test]
    fn old_settings_keep_the_selected_adapter_without_custom_names() {
        let mut settings: Settings = serde_json::from_str(
            r#"{"adapter":"usb-host","ssid":"Existing network","nicknames":{"aa":"Phone"}}"#,
        )
        .unwrap();
        assert!(settings.adapter_names.is_empty());
        settings
            .adapter_names
            .insert("usb-host".into(), "Домашний Ralink".into());
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.adapter, "usb-host");
        assert_eq!(restored.ssid, "Existing network");
        assert_eq!(restored.nicknames["aa"], "Phone");
        assert_eq!(restored.adapter_names["usb-host"], "Домашний Ralink");
    }
    #[test]
    fn old_direct_settings_do_not_treat_a_legacy_adapter_as_an_explicit_choice() {
        let mut settings: Settings = serde_json::from_str(r#"{"network_mode":"wifi_direct","adapter":"old-usb"}"#).unwrap();
        assert!(!settings.adapter_selected);
        assert_eq!(settings.startup_adapter(),"");
        settings.adapter="intel".into();settings.adapter_selected=true;
        let restored: Settings=serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.startup_adapter(),"intel");
    }
    #[test]
    fn appearance_migration_and_color_themes_roundtrip() {
        let mut saved: Settings = serde_json::from_str(r#"{"theme":"light","terminal_effects":true}"#).unwrap();
        assert_eq!(saved.theme, "light");
        assert_eq!(saved.pixel_palette, "phosphor");
        for theme in ["phosphor", "amber", "cyan", "pixel"] {
            assert!(Settings::valid_theme(theme));
            saved.theme = theme.into();
            let restored: Settings = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
            assert_eq!(restored.theme, theme);
            assert!(!serde_json::to_string(&restored).unwrap().contains("terminal_effects"));
        }
        assert!(!Settings::valid_theme("unknown"));
        for palette in ["phosphor", "amber", "cyan"] {
            assert!(Settings::valid_pixel_palette(palette));
            saved.theme = "pixel".into();
            saved.pixel_palette = palette.into();
            let restored: Settings = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
            assert_eq!(restored.theme, "pixel");
            assert_eq!(restored.pixel_palette, palette);
        }
        assert!(!Settings::valid_pixel_palette("light"));
        for palette in ["phosphor", "amber", "cyan"] {
            saved.theme = "pixel".into();
            saved.pixel_palette = palette.into();
            saved.normalize_appearance();
            assert_eq!(saved.theme, palette);
        }
        let themes: Vec<serde_json::Value> = serde_json::from_str(include_str!("../ui/themes.json")).unwrap();
        assert_eq!(themes.len(), 35);
        for theme in themes {
            let id = theme["id"].as_str().unwrap();
            assert!(Settings::valid_theme(id));
            saved.theme = id.into();
            saved.normalize_appearance();
            let restored: Settings = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
            assert_eq!(restored.theme, id);
        }
    }
}
