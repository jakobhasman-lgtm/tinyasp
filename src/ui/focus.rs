//! Keeps the cursor in the program the person types into.

/// After a click. Windows: the window never takes the focus, there is nothing to give back.
#[cfg(not(target_os = "macos"))]
pub fn give_back() {}

/// macOS makes a clicked program the active one whatever its window says. Hiding it makes the previous one active
/// again; then the window comes back without becoming active.
#[cfg(target_os = "macos")]
pub fn give_back() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    if !app.isActive() {
        return;
    }
    app.hide(None);
    dioxus::prelude::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        if let Some(main) = MainThreadMarker::new() {
            NSApplication::sharedApplication(main).unhideWithoutActivation();
        }
    });
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> isize;
    fn SetForegroundWindow(window: isize) -> i32;
}

/// The program that had the focus before this one borrowed it to hear a key press.
#[derive(Clone, Copy)]
pub struct Borrowed(#[cfg(windows)] isize);

pub fn borrow() -> Borrowed {
    let window = dioxus::desktop::window();
    // SAFETY: takes nothing; returns a handle or 0
    #[cfg(windows)]
    let borrowed = Borrowed(unsafe { GetForegroundWindow() });
    #[cfg(not(windows))]
    let borrowed = Borrowed();
    window.set_focusable(true);
    window.set_focus();
    borrowed
}

impl Borrowed {
    pub fn give_back(self) {
        dioxus::desktop::window().set_focusable(false);
        // SAFETY: a handle that is no longer valid is refused by the system
        #[cfg(windows)]
        unsafe {
            SetForegroundWindow(self.0);
        }
        give_back();
    }
}
