//! Keeps the cursor in the program the person types into.

/// Windows: the window never takes the focus, there is nothing to give back.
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
