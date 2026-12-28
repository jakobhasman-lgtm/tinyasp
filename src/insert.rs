//! Puts text where the cursor is, through the clipboard: a line break in pasted text does not press Enter in messengers.

use arboard::{Clipboard, ImageData};
use enigo::{Direction, Enigo, Key, Keyboard, NewConError, Settings};
use std::{path::PathBuf, thread::sleep, time::Duration};

enum Saved {
    Text(String),
    Image(ImageData<'static>),
    Files(Vec<PathBuf>),
    Nothing,
}

fn save(clipboard: &mut Clipboard) -> Saved {
    if let Ok(files) = clipboard.get().file_list() {
        Saved::Files(files)
    } else if let Ok(text) = clipboard.get_text() {
        Saved::Text(text)
    } else if let Ok(image) = clipboard.get_image() {
        Saved::Image(image)
    } else {
        Saved::Nothing
    }
}

fn restore(clipboard: &mut Clipboard, saved: Saved) {
    // the text is already pasted: a clipboard that cannot be restored is not worth an error
    let _ = match saved {
        Saved::Text(text) => clipboard.set_text(text),
        Saved::Image(image) => clipboard.set_image(image),
        Saved::Files(files) => clipboard.set().file_list(&files),
        Saved::Nothing => clipboard.clear(),
    };
}

pub fn copy(text: &str) -> Result<(), String> {
    Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| format!("Не удалось скопировать ({e})"))
}

pub fn paste(text: &str) -> Result<(), String> {
    let failed = |e: String| format!("Не удалось вставить текст. Скопируйте его отсюда ({e})");
    let mut keys = Enigo::new(&Settings::default()).map_err(|e| match e {
        NewConError::NoPermission => "Чтобы вставлять текст, разрешите программе «Универсальный доступ» в настройках macOS".to_string(),
        e => failed(e.to_string()),
    })?;
    let mut clipboard = Clipboard::new().map_err(|e| failed(e.to_string()))?;
    let saved = save(&mut clipboard);
    clipboard.set_text(text).map_err(|e| failed(e.to_string()))?;
    sleep(Duration::from_millis(50));
    wait_for_released_keys();
    let pressed = press_paste(&mut keys).map_err(|e| failed(e.to_string()));
    // the other program reads the clipboard a moment after the keys
    sleep(Duration::from_millis(400));
    restore(&mut clipboard, saved);
    pressed
}

/// Keys of the hotkey that are still down would turn Ctrl+V into something else.
#[cfg(windows)]
fn wait_for_released_keys() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    // Shift, Ctrl, Alt, both Win keys
    const HELD: [i32; 5] = [0x10, 0x11, 0x12, 0x5B, 0x5C];
    for _ in 0..100 {
        // SAFETY: only reads the state of a key; it is negative while the key is down
        if HELD.iter().all(|k| unsafe { GetAsyncKeyState(*k) } >= 0) {
            return;
        }
        sleep(Duration::from_millis(20));
    }
}

#[cfg(not(windows))]
fn wait_for_released_keys() {
    sleep(Duration::from_millis(150));
}

fn press_paste(keys: &mut Enigo) -> enigo::InputResult<()> {
    // the V key by its place: looking letters up is only allowed on the main thread on macOS
    #[cfg(target_os = "macos")]
    let (modifier, v) = (Key::Meta, Key::Other(9));
    #[cfg(not(target_os = "macos"))]
    let (modifier, v) = (Key::Control, Key::V);
    // may still be held from the hotkey
    keys.key(Key::Shift, Direction::Release)?;
    keys.key(modifier, Direction::Press)?;
    let clicked = keys.key(v, Direction::Click);
    keys.key(modifier, Direction::Release)?;
    clicked
}
