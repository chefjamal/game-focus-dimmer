use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    #[default]
    Default,
    AlwaysDim,
    NeverDim,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppRule {
    pub process_name: String,
    pub action: Action,
    pub dim_percent: Option<i32>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MonitorRule {
    pub device_name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    pub dim_percent: Option<i32>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub config_version: u32,
    pub enabled: bool,
    pub dim_percent: i32,
    pub mode: String,
    pub blocklist: Vec<String>,
    pub allowlist: Vec<String>,
    pub app_rules: Vec<AppRule>,
    pub monitor_rules: Vec<MonitorRule>,
    pub fullscreen_coverage_percent: i32,
    pub trigger_delay_ms: i32,
    pub release_delay_ms: i32,
    pub fade_duration_ms: i32,
    pub poll_interval_ms: i32,
    pub hotkey_enabled: bool,
    pub hotkey: String,
    pub prompt_for_unknown_apps: bool,
    pub show_notifications: bool,
    pub first_run_completed: bool,
    pub pause_when_auto_pause_apps_running: bool,
    pub auto_pause_processes: Vec<String>,
    pub any_display: bool,
    pub reveal_under_cursor: bool,
    pub check_for_updates: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_version: 3,
            enabled: true,
            dim_percent: 70,
            mode: "blocklist".into(),
            blocklist: names(
                "chrome,msedge,firefox,brave,opera,opera_gx,vivaldi,iexplore,chromium,msedgewebview2,vlc,mpv,mpc-hc64,mpc-hc,wmplayer,spotify,telegram,discord,slack,teams,zoom,explorer,photos,microsoft.photos,movies & tv,applicationframehost",
            ),
            allowlist: Vec::new(),
            app_rules: Vec::new(),
            monitor_rules: Vec::new(),
            fullscreen_coverage_percent: 98,
            trigger_delay_ms: 1200,
            release_delay_ms: 400,
            fade_duration_ms: 250,
            poll_interval_ms: 500,
            hotkey_enabled: true,
            hotkey: "Ctrl+Alt+D".into(),
            prompt_for_unknown_apps: true,
            show_notifications: true,
            first_run_completed: true,
            pause_when_auto_pause_apps_running: true,
            auto_pause_processes: names("obs64,obs32,obs"),
            any_display: false,
            reveal_under_cursor: false,
            check_for_updates: false,
            extra: BTreeMap::new(),
        }
    }
}

pub fn process_name(value: &str) -> String {
    let name = value
        .trim()
        .trim_matches('"')
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).trim().to_owned()
}

pub fn names(text: &str) -> Vec<String> {
    let mut list: Vec<_> = text
        .split(['\n', ',', ';'])
        .map(process_name)
        .filter(|s| !s.is_empty())
        .collect();
    list.sort();
    list.dedup();
    list
}

impl Settings {
    pub fn normalize(&mut self) {
        self.config_version = self.config_version.max(3);
        self.first_run_completed = true;
        self.mode.make_ascii_lowercase();
        self.dim_percent = self.dim_percent.clamp(10, 95);
        self.fullscreen_coverage_percent = self.fullscreen_coverage_percent.clamp(85, 100);
        self.trigger_delay_ms = self.trigger_delay_ms.clamp(0, 10000);
        self.release_delay_ms = self.release_delay_ms.clamp(0, 10000);
        self.fade_duration_ms = self.fade_duration_ms.clamp(0, 3000);
        self.poll_interval_ms = self.poll_interval_ms.clamp(200, 2000);
        self.hotkey = self.hotkey.trim().to_owned();
        for list in [
            &mut self.blocklist,
            &mut self.allowlist,
            &mut self.auto_pause_processes,
        ] {
            *list = names(&list.join("\n"));
        }
        let mut apps = BTreeMap::new();
        for mut rule in self.app_rules.drain(..) {
            rule.process_name = process_name(&rule.process_name);
            rule.dim_percent = rule.dim_percent.map(|v| v.clamp(10, 95));
            if !rule.process_name.is_empty() {
                apps.insert(rule.process_name.clone(), rule);
            }
        }
        self.app_rules = apps.into_values().collect();
        let mut displays = BTreeMap::new();
        for mut rule in self.monitor_rules.drain(..) {
            rule.device_name = rule.device_name.trim().to_uppercase();
            rule.dim_percent = rule.dim_percent.map(|v| v.clamp(10, 95));
            if !rule.device_name.is_empty() {
                displays.insert(rule.device_name.clone(), rule);
            }
        }
        self.monitor_rules = displays.into_values().collect();
    }

    pub fn app(&self, name: &str) -> Option<&AppRule> {
        self.app_rules.iter().find(|r| r.process_name == name)
    }

    pub fn display(&self, device: &str) -> Option<&MonitorRule> {
        self.monitor_rules
            .iter()
            .find(|r| r.device_name.eq_ignore_ascii_case(device))
    }

    pub fn allows(&self, name: &str) -> bool {
        if name.is_empty() {
            return false;
        }
        match self.app(name).map(|a| a.action).unwrap_or_default() {
            Action::AlwaysDim => true,
            Action::NeverDim => false,
            Action::Default if self.mode == "allowlist" => self.allowlist.iter().any(|a| a == name),
            Action::Default => !self.blocklist.iter().any(|a| a == name),
        }
    }

    pub fn level(&self, device: &str, name: &str) -> i32 {
        let monitor = self.display(device);
        if monitor.is_some_and(|m| !m.enabled) {
            return 0;
        }
        self.app(name)
            .and_then(|a| a.dim_percent)
            .or_else(|| monitor.and_then(|m| m.dim_percent))
            .unwrap_or(self.dim_percent)
    }

    pub fn parse(json: &str) -> Result<Self, String> {
        let text = json.trim_start_matches('\u{feff}');
        let mut value: serde_json::Value = serde_json::from_str(text)
            .or_else(|_| serde_json::from_slice(&legacy_json(text)))
            .map_err(|e| e.to_string())?;
        let obj = value
            .as_object_mut()
            .ok_or("Expected a JSON settings object.")?;
        if !obj.keys().any(|k| {
            matches!(
                k.as_str(),
                "ConfigVersion"
                    | "DimPercent"
                    | "Mode"
                    | "Enabled"
                    | "AppRules"
                    | "MonitorRules"
                    | "Hotkey"
                    | "Allowlist"
                    | "Blocklist"
                    | "TriggerDelayMs"
                    | "FadeDurationMs"
                    | "FullscreenCoveragePercent"
            )
        }) {
            return Err("This file does not look like Game Focus Dimmer settings.".into());
        }
        if !obj.contains_key("ReleaseDelayMs")
            && let Some(delay) = obj.get("TriggerDelayMs").cloned()
        {
            obj.insert("ReleaseDelayMs".into(), delay);
        }
        if let Some(items) = obj.get_mut("AppRules").and_then(|v| v.as_array_mut()) {
            for rule in items {
                if let Some(index) = rule["Action"].as_u64().filter(|n| *n <= 2) {
                    rule["Action"] = ["Default", "AlwaysDim", "NeverDim"][index as usize].into();
                }
            }
        }
        let mut settings: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        settings.normalize();
        if settings.mode != "blocklist" && settings.mode != "allowlist" {
            return Err("Mode must be blocklist or allowlist.".into());
        }
        Ok(settings)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        Self::parse(&fs::read_to_string(path).map_err(|e| e.to_string())?)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let data = serde_json::to_vec_pretty(self)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        let result = file.write_all(&data).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

// System.Text.Json accepted comments and trailing commas. Keep strings (including
// escaped quotes, paths and URLs) intact while accepting those files on import.
fn legacy_json(text: &str) -> Vec<u8> {
    let mut data = text.as_bytes().to_vec();
    let mut quoted = false;
    let mut i = 0;
    let mut comma = None;
    while i < data.len() {
        let c = data[i];
        if quoted {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                quoted = false;
            }
        } else if data[i..].starts_with(b"//") {
            while i < data.len() && data[i] != b'\n' {
                data[i] = b' ';
                i += 1;
            }
        } else if data[i..].starts_with(b"/*") {
            let Some(len) = data[i + 2..].windows(2).position(|w| w == b"*/") else {
                return vec![];
            };
            data[i..i + len + 4].fill(b' ');
            i += len + 3;
        } else if !c.is_ascii_whitespace() {
            if matches!(c, b'}' | b']')
                && let Some(pos) = comma
            {
                data[pos] = b' ';
            }
            comma = (c == b',').then_some(i);
            quoted = c == b'"';
        }
        i += 1;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrates_csharp_and_preserves_unknown_fields() {
        let json = r#"{
            // Original file
            "ConfigVersion": 2, "TriggerDelayMs": 750, "Hotkey":"Ctrl\u002BAlt\u002BD",
            "AppRules":[{"ProcessName":"One","Action":1},{"ProcessName":"ONE.EXE","Action":"NeverDim","Notes":"https://host/*a*/",},],
            "MonitorRules":[{"DeviceName":"\\\\.\\DISPLAY2","DimPercent":100}],
            "Extra":true, /* end */
        }"#;
        let s = Settings::parse(json).unwrap();
        assert_eq!(s.release_delay_ms, 750);
        assert_eq!(s.hotkey, "Ctrl+Alt+D");
        assert_eq!(s.app_rules.len(), 1);
        assert!(!s.allows("one"));
        assert_eq!(
            s.app("one").unwrap().notes.as_deref(),
            Some("https://host/*a*/")
        );
        assert_eq!(s.level(r"\\.\DISPLAY2", "game"), 95);
        assert_eq!(s.extra["Extra"], true);
        assert_eq!(
            Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap(),
            s
        );
    }

    #[test]
    fn explicit_rules_override_lists_and_levels_respect_opt_outs() {
        let mut s = Settings::parse(r#"{"Mode":"Allowlist","Allowlist":["game.exe","GAME"],"AppRules":[
            {"ProcessName":"GAME","Action":"NeverDim"},{"ProcessName":"C:\\Games\\Other.exe","Action":"AlwaysDim","DimPercent":88}],
            "MonitorRules":[{"DeviceName":"B","DimPercent":34},{"DeviceName":"C","Enabled":false}]}"#).unwrap();
        assert!(s.allows("other") && !s.allows("game") && !s.allows("unknown"));
        assert_eq!(
            (
                s.level("B", "other"),
                s.level("B", "game"),
                s.level("C", "other")
            ),
            (88, 34, 0)
        );
        s.mode = "blocklist".into();
        assert!(s.allows("unknown") && !s.allows("game") && !s.allows("chrome"));
    }

    #[test]
    fn rejects_broken_files_and_keeps_intentionally_empty_lists() {
        for invalid in [
            r#"{"Mode":"foo"}"#,
            "{",
            "null",
            r#"{"other":1}"#,
            r#"{"Enabled":1}"#,
        ] {
            assert!(Settings::parse(invalid).is_err());
        }
        let s =
            Settings::parse(r#"{"Blocklist":[],"DimPercent":-1,"FadeDurationMs":99999}"#).unwrap();
        assert!(s.allows("chrome"));
        assert_eq!((s.dim_percent, s.fade_duration_ms), (10, 3000));
    }
}
