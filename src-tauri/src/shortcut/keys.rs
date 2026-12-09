use handy_keys::{Hotkey, Key, KeyEvent, Modifiers};
use std::str::FromStr;

fn parse_modifier_token(token: &str) -> Option<Modifiers> {
    let normalized: String = token
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect();

    match normalized.as_str() {
        "ctrl" | "control" => Some(Modifiers::CTRL),
        "leftctrl" | "leftcontrol" | "ctrlleft" | "controlleft" | "lctrl" => {
            Some(Modifiers::CTRL_LEFT)
        }
        "rightctrl" | "rightcontrol" | "ctrlright" | "controlright" | "rctrl" => {
            Some(Modifiers::CTRL_RIGHT)
        }

        "alt" | "opt" | "option" => Some(Modifiers::OPT),
        "leftalt" | "leftopt" | "leftoption" | "altleft" | "optleft" | "optionleft" | "lalt"
        | "lopt" => Some(Modifiers::OPT_LEFT),
        "rightalt" | "rightopt" | "rightoption" | "altright" | "optright" | "optionright"
        | "ralt" | "ropt" | "altgr" => Some(Modifiers::OPT_RIGHT),

        "shift" => Some(Modifiers::SHIFT),
        "leftshift" | "shiftleft" | "lshift" => Some(Modifiers::SHIFT_LEFT),
        "rightshift" | "shiftright" | "rshift" => Some(Modifiers::SHIFT_RIGHT),

        "cmd" | "command" | "meta" | "super" | "win" | "windows" => Some(Modifiers::CMD),
        "leftcmd" | "leftcommand" | "leftmeta" | "leftsuper" | "leftwin" | "cmdleft"
        | "commandleft" | "lcmd" => Some(Modifiers::CMD_LEFT),
        "rightcmd" | "rightcommand" | "rightmeta" | "rightsuper" | "rightwin" | "cmdright"
        | "commandright" | "rcmd" => Some(Modifiers::CMD_RIGHT),

        "fn" | "function" => Some(Modifiers::FN),
        _ => None,
    }
}

pub fn parse_shortcut_string(input: &str) -> Result<Hotkey, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Shortcut cannot be empty".to_string());
    }

    let mut modifiers = Modifiers::empty();
    let mut key: Option<Key> = None;

    for raw_part in trimmed.split('+') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(m) = parse_modifier_token(part) {
            modifiers |= m;
        } else {
            if key.is_some() {
                return Err(format!(
                    "Shortcut '{trimmed}' has more than one non-modifier key ('{part}')"
                ));
            }
            let parsed_key = Key::from_str(part)
                .map_err(|_| format!("Unrecognized key '{part}' in shortcut '{trimmed}'"))?;
            key = Some(parsed_key);
        }
    }

    Hotkey::new(modifiers, key).map_err(|e| format!("Invalid shortcut '{trimmed}': {e}"))
}

fn format_modifier_tokens(mods: Modifiers) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();

    if mods.contains(Modifiers::CTRL) {
        parts.push("Ctrl".to_string());
    } else if mods.contains(Modifiers::CTRL_LEFT) {
        parts.push("Left Ctrl".to_string());
    } else if mods.contains(Modifiers::CTRL_RIGHT) {
        parts.push("Right Ctrl".to_string());
    }

    #[cfg(target_os = "macos")]
    let (opt_both, opt_left, opt_right) = ("Option", "Left Option", "Right Option");
    #[cfg(not(target_os = "macos"))]
    let (opt_both, opt_left, opt_right) = ("Alt", "Left Alt", "Right Alt");

    if mods.contains(Modifiers::OPT) {
        parts.push(opt_both.to_string());
    } else if mods.contains(Modifiers::OPT_LEFT) {
        parts.push(opt_left.to_string());
    } else if mods.contains(Modifiers::OPT_RIGHT) {
        parts.push(opt_right.to_string());
    }

    if mods.contains(Modifiers::SHIFT) {
        parts.push("Shift".to_string());
    } else if mods.contains(Modifiers::SHIFT_LEFT) {
        parts.push("Left Shift".to_string());
    } else if mods.contains(Modifiers::SHIFT_RIGHT) {
        parts.push("Right Shift".to_string());
    }

    if mods.contains(Modifiers::CMD) {
        parts.push("Cmd".to_string());
    } else if mods.contains(Modifiers::CMD_LEFT) {
        parts.push("Left Cmd".to_string());
    } else if mods.contains(Modifiers::CMD_RIGHT) {
        parts.push("Right Cmd".to_string());
    }

    if mods.contains(Modifiers::FN) {
        parts.push("Fn".to_string());
    }

    parts
}

fn format_key_token(key: Key) -> String {
    match key {
        Key::LeftArrow => "Left".to_string(),
        Key::RightArrow => "Right".to_string(),
        Key::UpArrow => "Up".to_string(),
        Key::DownArrow => "Down".to_string(),
        other => other.to_string(),
    }
}

pub fn format_hotkey(hotkey: &Hotkey) -> String {
    let mut parts = format_modifier_tokens(hotkey.modifiers);
    if let Some(key) = hotkey.key {
        parts.push(format_key_token(key));
    }
    parts.join("+")
}

pub fn format_key_event_tokens(event: &KeyEvent) -> Vec<String> {
    let mut parts = format_modifier_tokens(event.modifiers);
    if event.is_key_down {
        if let Some(key) = event.key {
            parts.push(format_key_token(key));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_modifier_only_shortcuts() {
        let hk = parse_shortcut_string("Ctrl+Shift+Space").unwrap();
        assert_eq!(hk.modifiers, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(hk.key, Some(Key::Space));
        assert_eq!(format_hotkey(&hk), "Ctrl+Shift+Space");

        let ralt = parse_shortcut_string("Right Alt").unwrap();
        assert_eq!(ralt.modifiers, Modifiers::OPT_RIGHT);
        assert_eq!(ralt.key, None);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(format_hotkey(&ralt), "Right Alt");

        let ropt = parse_shortcut_string("Right Option").unwrap();
        assert_eq!(ropt.modifiers, Modifiers::OPT_RIGHT);

        let fn_only = parse_shortcut_string("Fn").unwrap();
        assert_eq!(fn_only.modifiers, Modifiers::FN);
        assert_eq!(fn_only.key, None);
        assert_eq!(format_hotkey(&fn_only), "Fn");

        let esc = parse_shortcut_string("Escape").unwrap();
        assert_eq!(esc.modifiers, Modifiers::empty());
        assert_eq!(esc.key, Some(Key::Escape));
        assert_eq!(format_hotkey(&esc), "Escape");

        assert!(parse_shortcut_string("").is_err());
        assert!(parse_shortcut_string("Ctrl+NotARealKeyName").is_err());
    }

    #[test]
    fn parses_dom_captured_shortcut_strings() {
        let samples = [
            "Left Ctrl+Left Alt+Space",
            "Right Alt",
            "Right Option",
            "Right Ctrl+Right Shift",
            "Left Ctrl+Shift+Return",
            "Left Alt+Delete",
            "Left Ctrl+ForwardDelete",
            "PrintScreen",
            "Pause",
            "Left Ctrl+`",
            "Left Ctrl+-",
            "Left Ctrl+=",
            "Left Ctrl+[",
            "Left Ctrl+]",
            "Left Ctrl+\\",
            "Left Ctrl+;",
            "Left Ctrl+'",
            "Left Ctrl+,",
            "Left Ctrl+.",
            "Left Ctrl+/",
            "Keypad0",
            "KeypadPlus",
            "Left Ctrl+Left",
            "Left Ctrl+Right",
            "Left Ctrl+Up",
            "Left Ctrl+Down",
            "Left Cmd+Shift+A",
        ];

        for combo in samples {
            assert!(
                parse_shortcut_string(combo).is_ok(),
                "expected DOM-captured shortcut '{combo}' to parse cleanly"
            );
        }
    }
}
