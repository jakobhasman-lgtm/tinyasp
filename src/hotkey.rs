//! The key or keys that start and stop a recording.

pub use global_hotkey::hotkey::{Code, HotKey, Modifiers};

pub const DEFAULT: &str = "CmdOrCtrl+Shift+Space";

/// The hotkey from the settings, or the default one if that is damaged.
pub fn parse(saved: &str) -> HotKey {
    saved.parse().unwrap_or_else(|_| DEFAULT.parse().expect("the default hotkey is valid"))
}

#[derive(Debug, PartialEq)]
pub enum Press {
    /// Only Ctrl, Shift and the like so far.
    Incomplete,
    Cancel,
    Refused(&'static str),
    Chosen(HotKey),
}

/// What a key press means while the person chooses a hotkey.
pub fn choose(key: Code, mods: Modifiers) -> Press {
    use Code::*;
    let command = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    let mods = mods & (Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::META);
    if matches!(key, ControlLeft | ControlRight | ShiftLeft | ShiftRight | AltLeft | AltRight | MetaLeft | MetaRight) {
        return Press::Incomplete;
    }
    if key == Escape && mods.is_empty() {
        return Press::Cancel;
    }
    // the program itself presses paste, and the others are needed everywhere
    if mods == command && matches!(key, KeyV | KeyC | KeyX | KeyZ | KeyA) {
        return Press::Refused("Это сочетание нужно для работы с текстом. Выберите другое");
    }
    let alone = matches!(key, Pause | ScrollLock | Insert | PrintScreen) || function_key(key);
    if !alone && !mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META) {
        return Press::Refused("Этой клавишей печатают. Добавьте Ctrl или Alt либо выберите F1–F12");
    }
    let hotkey = HotKey::new(Some(mods), key);
    // a key the system part does not know could not be read back from the settings
    match hotkey.to_string().parse::<HotKey>() {
        Ok(same) if same == hotkey => Press::Chosen(hotkey),
        _ => Press::Refused("Эту клавишу назначить нельзя. Выберите другую"),
    }
}

fn function_key(key: Code) -> bool {
    key.to_string().strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok())
}

/// The keys as they are written on the keyboard.
pub fn labels(hotkey: &HotKey) -> Vec<String> {
    let mac = cfg!(target_os = "macos");
    let mods = [
        (Modifiers::CONTROL, if mac { "⌃" } else { "Ctrl" }),
        (Modifiers::ALT, if mac { "⌥" } else { "Alt" }),
        (Modifiers::SHIFT, if mac { "⇧" } else { "Shift" }),
        (Modifiers::SUPER, if mac { "⌘" } else { "Win" }),
    ];
    let mut out: Vec<String> = mods.iter().filter(|(m, _)| hotkey.mods.contains(*m)).map(|(_, l)| l.to_string()).collect();
    let name = hotkey.key.to_string();
    out.push(match name.as_str() {
        "Space" => "Пробел".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        "Backquote" => "`".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "BracketLeft" => "[".into(),
        "BracketRight" => "]".into(),
        "Backslash" => "\\".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        other => match (other.strip_prefix("Key").or(other.strip_prefix("Digit")), other.strip_prefix("Numpad")) {
            (Some(key), _) => key.into(),
            (_, Some(key)) => format!("Num {key}"),
            _ => name,
        },
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers::empty();

    #[test]
    fn typing_keys_need_a_modifier_and_function_keys_do_not() {
        assert!(matches!(choose(Code::F8, NONE), Press::Chosen(_)));
        assert!(matches!(choose(Code::Pause, NONE), Press::Chosen(_)));
        assert!(matches!(choose(Code::KeyD, Modifiers::ALT), Press::Chosen(_)));
        for mods in [NONE, Modifiers::SHIFT] {
            assert!(matches!(choose(Code::KeyD, mods), Press::Refused(_)));
            assert!(matches!(choose(Code::Space, mods), Press::Refused(_)));
        }
    }

    #[test]
    fn waits_for_a_key_and_escape_cancels() {
        assert_eq!(choose(Code::ControlLeft, Modifiers::CONTROL), Press::Incomplete);
        assert_eq!(choose(Code::Escape, NONE), Press::Cancel);
    }

    #[test]
    fn never_takes_paste_away() {
        let command = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
        assert!(matches!(choose(Code::KeyV, command), Press::Refused(_)));
        assert!(matches!(choose(Code::KeyV, command | Modifiers::ALT), Press::Chosen(_)));
    }

    #[test]
    fn chosen_keys_survive_saving() {
        for (key, mods) in [(Code::F8, NONE), (Code::KeyD, Modifiers::ALT | Modifiers::META), (Code::Numpad5, Modifiers::CONTROL), (Code::Backquote, Modifiers::ALT)] {
            let Press::Chosen(hotkey) = choose(key, mods) else { panic!("{key}") };
            assert_eq!(parse(&hotkey.to_string()), hotkey);
        }
        assert_eq!(parse("nonsense"), parse(DEFAULT));
        assert_eq!(parse(""), parse(DEFAULT));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn labels_are_what_the_keyboard_says() {
        assert_eq!(labels(&parse(DEFAULT)), ["Ctrl", "Shift", "Пробел"]);
        assert_eq!(labels(&parse("F8")), ["F8"]);
        assert_eq!(labels(&parse("alt+super+KeyD")), ["Alt", "Win", "D"]);
        assert_eq!(labels(&parse("control+Numpad5")), ["Ctrl", "Num 5"]);
    }
}
