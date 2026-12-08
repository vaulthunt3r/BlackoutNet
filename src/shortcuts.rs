use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub code: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}
impl Binding {
    pub fn virtual_key(&self) -> Option<u32> {
        let code = self.code.as_str();
        if code.len() == 4 && code.starts_with("Key") && code.as_bytes()[3].is_ascii_uppercase() {
            return Some(code.as_bytes()[3] as u32);
        }
        if code.len() == 6 && code.starts_with("Digit") && code.as_bytes()[5].is_ascii_digit() {
            return Some(code.as_bytes()[5] as u32);
        }
        if let Some(n) = code.strip_prefix('F').and_then(|v| v.parse::<u32>().ok()).filter(|v| (1..=11).contains(v)) {
            if code == format!("F{n}") { return Some(0x6f + n); }
        }
        match code {
            "Enter" => Some(0x0d), "Space" => Some(0x20), "Comma" => Some(0xbc),
            "Period" => Some(0xbe), "Slash" => Some(0xbf), "Backslash" => Some(0xdc),
            "Minus" => Some(0xbd), "Equal" => Some(0xbb), "BracketLeft" => Some(0xdb),
            "BracketRight" => Some(0xdd), "ArrowLeft" => Some(0x25), "ArrowUp" => Some(0x26),
            "ArrowRight" => Some(0x27), "ArrowDown" => Some(0x28), "Home" => Some(0x24),
            "End" => Some(0x23), "PageUp" => Some(0x21), "PageDown" => Some(0x22),
            "Insert" => Some(0x2d), "Delete" => Some(0x2e), _ => None,
        }
    }
    pub fn modifiers(&self) -> u32 {
        u32::from(self.alt) | (u32::from(self.ctrl) << 1) | (u32::from(self.shift) << 2)
    }
    pub fn validate(&self, global: bool) -> Result<(), String> {
        if self.virtual_key().is_none() { return Err("Use a letter, number, F1–F11, or a supported navigation key. Esc and Tab keep their usual behavior.".into()); }
        if !self.ctrl && !self.alt && !self.code.starts_with('F') { return Err("Include Ctrl or Alt, or use an F1–F11 key.".into()); }
        if (self.alt && self.code == "F4") || (self.ctrl && self.alt && self.code == "Delete")
            || (self.ctrl && !self.alt && !self.shift && ["KeyA","KeyC","KeyV","KeyX","KeyZ","KeyY"].contains(&self.code.as_str())) {
            return Err("This combination is reserved for Windows or text editing.".into());
        }
        if global && (!self.ctrl || (!self.alt && !self.shift)) { return Err("For the global shortcut, include Ctrl + Alt or Ctrl + Shift.".into()); }
        Ok(())
    }
}
#[derive(Deserialize)]
pub struct Definition { pub id: String, pub label: String, pub scope: String, pub default: Option<Binding> }
pub fn catalog() -> &'static [Definition] {
    static CATALOG: OnceLock<Vec<Definition>> = OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(include_str!("../ui/shortcuts.json")).expect("Valid bundled shortcuts"))
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Preferences(pub BTreeMap<String, Option<Binding>>);
impl Default for Preferences {
    fn default() -> Self { Self(catalog().iter().map(|d| (d.id.clone(),d.default.clone())).collect()) }
}
impl Preferences {
    pub fn with_defaults(mut self) -> Self {
        for d in catalog() { self.0.entry(d.id.clone()).or_insert_with(|| d.default.clone()); }
        self
    }
    pub fn global(&self) -> Option<Binding> { self.0.get("toggle_window").cloned().flatten() }
    pub fn validate(&self) -> Result<(), String> {
        for (id, binding) in &self.0 {
            let d = catalog().iter().find(|d| &d.id == id).ok_or("Unknown shortcut action.")?;
            if let Some(binding) = binding {
                binding.validate(d.scope == "global")?;
                if let Some(other) = catalog().iter().find(|other| other.id != *id && self.0.get(&other.id) == Some(&Some(binding.clone()))) {
                    return Err(format!("This combination is already assigned to {}.", other.label));
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn binding(code:&str,ctrl:bool,alt:bool,shift:bool)->Binding{Binding{code:code.into(),ctrl,alt,shift}}
    #[test] fn defaults_are_valid_and_network_and_global_are_opt_in(){let p=Preferences::default();assert!(p.validate().is_ok());assert_eq!(p.0["toggle_network"],None);assert_eq!(p.global(),None);}
    #[test] fn migration_preserves_disabled_keys(){let p:Preferences=serde_json::from_str(r#"{"help":null}"#).unwrap();let p=p.with_defaults();assert_eq!(p.0["help"],None);assert!(p.0["overview"].is_some());assert!(p.validate().is_ok());}
    #[test] fn duplicate_and_unknown_actions_are_rejected(){let mut p=Preferences::default();p.0.insert("toggle_network".into(),p.0["help"].clone());assert!(p.validate().is_err());p.0.insert("physical_adapter_power".into(),None);assert!(p.validate().is_err());}
    #[test] fn text_editing_and_system_keys_are_protected(){for b in [binding("KeyC",true,false,false),binding("KeyQ",false,false,false),binding("Escape",true,false,false),binding("F12",false,false,false),binding("F4",false,true,false)]{assert!(b.validate(false).is_err());}assert!(binding("Enter",true,false,false).validate(false).is_ok());assert!(binding("KeyC",true,false,true).validate(false).is_ok());}
    #[test] fn global_requires_modifiers_and_roundtrips(){let b=binding("KeyB",true,true,false);assert_eq!(b.virtual_key(),Some(0x42));assert_eq!(b.modifiers(),3);assert!(b.validate(true).is_ok());assert!(binding("F1",false,false,false).validate(true).is_err());let mut p=Preferences::default();p.0.insert("toggle_window".into(),Some(b));assert_eq!(serde_json::from_str::<Preferences>(&serde_json::to_string(&p).unwrap()).unwrap(),p);}
}
