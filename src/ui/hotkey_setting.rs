//! Choosing the hotkey, and keeping it registered with the system.

use super::{components::*, focus};
use crate::{
    app::Command,
    hotkey::{self, HotKey, Press},
};
use dioxus::{
    desktop::{HotKeyState, ShortcutHandle, window},
    prelude::*,
};

/// The one hotkey of the program.
#[derive(Clone, Copy, PartialEq)]
pub struct Shortcut {
    handle: Signal<Option<ShortcutHandle>>,
    send: Callback<Command>,
}

pub fn use_hotkey(send: Callback<Command>) -> Shortcut {
    Shortcut { handle: use_signal(|| None), send }
}

impl Shortcut {
    /// Replaces the hotkey. False: another program has it, and now there is none.
    pub fn set(mut self, hotkey: HotKey) -> bool {
        self.clear();
        let send = self.send;
        let handle = window().create_shortcut(hotkey, move |state| {
            // on release: the keys are up again by the time the text is typed
            if state == HotKeyState::Released {
                send(Command::Toggle);
            }
        });
        self.handle.set(handle.ok());
        self.handle.peek().is_some()
    }

    fn clear(&mut self) {
        if let Some(old) = self.handle.take() {
            window().remove_shortcut(old);
        }
    }
}

#[component]
pub fn HotkeySetting(current: String, mut shortcut: Shortcut, mut taken: Signal<bool>, send: Callback<Command>) -> Element {
    // while choosing: where the focus came from
    let mut choosing = use_signal(|| None::<focus::Borrowed>);
    let mut problem = use_signal(|| None::<&'static str>);
    let saved = hotkey::parse(&current);

    let mut stop = move || {
        if let Some(borrowed) = choosing.take() {
            borrowed.give_back();
        }
    };
    let mut apply = move |new: HotKey| {
        stop();
        if shortcut.set(new) {
            taken.set(false);
            problem.set(None);
            send(Command::SetHotkey(new.to_string()));
        } else {
            problem.set(Some("Это сочетание занято другой программой. Выберите другое"));
            taken.set(!shortcut.set(saved));
        }
    };
    // leaving the settings in the middle of choosing
    use_drop(move || {
        if let Some(borrowed) = choosing.take() {
            borrowed.give_back();
            shortcut.set(saved);
        }
    });

    rsx! {
        div { class: "flex flex-col gap-3 px-4 py-3",
            div { class: "flex flex-col gap-1",
                span { class: "text-sm font-medium", "Клавиша записи" }
                span { class: "text-xs text-muted-foreground", "Начинает и останавливает запись из любой программы." }
            }
            if choosing().is_some() {
                div {
                    class: "flex items-center justify-between h-12 px-3 rounded-lg border border-ring bg-card text-sm outline-none ring-[3px] ring-ring/50",
                    tabindex: "0",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    onkeydown: move |e| {
                        e.prevent_default();
                        match hotkey::choose(e.code(), e.modifiers()) {
                            Press::Incomplete => {}
                            Press::Refused(why) => problem.set(Some(why)),
                            Press::Cancel => {
                                problem.set(None);
                                apply(saved);
                            }
                            Press::Chosen(new) => apply(new),
                        }
                    },
                    span { "Нажмите клавишу или сочетание…" }
                    span { class: "text-xs text-muted-foreground", "Esc отменяет" }
                }
            } else {
                div { class: "flex items-center justify-between h-12 px-3 rounded-lg border bg-card",
                    div { class: "flex items-center gap-1",
                        for key in hotkey::labels(&saved) {
                            Kbd { "{key}" }
                        }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| {
                            problem.set(None);
                            // or pressing the present hotkey would start a recording
                            shortcut.clear();
                            choosing.set(Some(focus::borrow()));
                        },
                        "Изменить"
                    }
                }
            }
            if let Some(problem) = problem() {
                p { class: "text-xs text-destructive", role: "alert", "{problem}" }
            }
            if choosing().is_none() && saved != hotkey::parse(hotkey::DEFAULT) {
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    class: "self-start text-muted-foreground",
                    onclick: move |_| apply(hotkey::parse(hotkey::DEFAULT)),
                    "Вернуть стандартное"
                }
            }
        }
    }
}
