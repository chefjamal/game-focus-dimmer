#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub modifiers: u32,
    pub key: u32,
}

impl Hotkey {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut modifiers, mut key) = (0, 0);
        for item in text.split('+') {
            let item = item.trim().to_ascii_uppercase();
            match item.as_str() {
                "CTRL" | "CONTROL" => modifiers |= 2,
                "ALT" => modifiers |= 1,
                "SHIFT" => modifiers |= 4,
                "WIN" | "WINDOWS" | "LWIN" | "RWIN" => modifiers |= 8,
                _ if key != 0 => return Err("Use just one key with the modifiers.".into()),
                s => {
                    key =
                        vk(s).ok_or_else(|| format!("Unsupported key “{s}”. Try Ctrl+Shift+F8."))?
                }
            }
        }
        if modifiers == 0 || key == 0 {
            return Err("Use at least one modifier and a key, e.g. Ctrl+Alt+D.".into());
        }
        Ok(Self { modifiers, key })
    }
}

fn vk(s: &str) -> Option<u32> {
    if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(u32::from(s.as_bytes()[0]));
    }
    if let Some(n) = s
        .strip_prefix('F')
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Some(0x6f + n);
    }
    if let Some(n) = s
        .strip_prefix("NUMPAD")
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| *n < 10)
    {
        return Some(0x60 + n);
    }
    Some(match s {
        "ESC" | "ESCAPE" => 27,
        "TAB" => 9,
        "SPACE" => 32,
        "ENTER" | "RETURN" => 13,
        "BACK" | "BACKSPACE" => 8,
        "DELETE" | "DEL" => 46,
        "INSERT" | "INS" => 45,
        "HOME" => 36,
        "END" => 35,
        "PAGEUP" | "PGUP" | "PRIOR" => 33,
        "PAGEDOWN" | "PGDN" | "NEXT" => 34,
        "UP" => 38,
        "DOWN" => 40,
        "LEFT" => 37,
        "RIGHT" => 39,
        "PAUSE" => 19,
        "PRINTSCREEN" | "PRTSC" | "SNAPSHOT" => 44,
        "OEMTILDE" | "OEM3" | "GRAVE" => 192,
        "OEMMINUS" => 189,
        "OEMPLUS" => 187,
        "OEMCOMMA" => 188,
        "OEMPERIOD" => 190,
        "ADD" => 107,
        "SUBTRACT" => 109,
        "DIVIDE" => 111,
        "MULTIPLY" => 106,
        "DECIMAL" => 110,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatible_with_old_shortcuts() {
        assert_eq!(
            Hotkey::parse(" ctrl + ALT + d "),
            Ok(Hotkey {
                modifiers: 3,
                key: 68
            })
        );
        assert_eq!(
            Hotkey::parse("Windows+shift+F24"),
            Ok(Hotkey {
                modifiers: 12,
                key: 135
            })
        );
        for bad in ["F8", "Ctrl", "Alt+Tab+D", "Ctrl+F25", "Ctrl++D", ""] {
            assert!(Hotkey::parse(bad).is_err());
        }
    }
}
