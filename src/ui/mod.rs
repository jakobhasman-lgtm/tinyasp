//! The window.

mod components;
mod focus;
mod hotkey_setting;

use crate::{
    app::{self, Command, Phase, Translation, View},
    download::TRANSLATION_MODEL,
    hotkey,
    lang::Lang,
    settings::data_dir,
    translate::Translator,
};
use components::*;
use dioxus::{
    desktop::{
        Config, LogicalSize, WindowBuilder, WindowCloseBehaviour,
        tao::dpi::PhysicalPosition,
        trayicon::{init_tray_icon, menu::{Menu, MenuItem}},
        use_tray_menu_event_handler, window,
    },
    prelude::*,
};
use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use hotkey_setting::{HotkeySetting, use_hotkey};
use icons::{ArrowLeft, ArrowRight, Copy, Languages, Mic, Minus, Settings, Square, X};

const CSS: &str = include_str!("../../assets/app.css");
const SIZE: LogicalSize<f64> = LogicalSize::new(400.0, 316.0);

pub fn launch() {
    let look = WindowBuilder::new()
        .with_title("Tiny Dictation")
        .with_inner_size(SIZE)
        .with_resizable(false)
        .with_maximizable(false)
        .with_decorations(false)
        .with_always_on_top(true)
        // clicks here must leave the cursor in the program the person types into
        .with_focusable(false)
        .with_focused(false);
    let config = Config::new()
        .with_window(look)
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_close_behaviour(WindowCloseBehaviour::WindowHides)
        .with_data_directory(data_dir().join("webview"))
        .with_custom_head(format!("<style>{CSS}</style>"))
        .with_on_window(|window, _| {
            // bottom right, above the taskbar or the Dock
            if let Some(screen) = window.current_monitor() {
                let (size, at, own) = (screen.size(), screen.position(), window.outer_size());
                let gap = |points: f64| (points * screen.scale_factor()) as i32;
                window.set_outer_position(PhysicalPosition::new(
                    at.x + size.width as i32 - own.width as i32 - gap(24.0),
                    at.y + size.height as i32 - own.height as i32 - gap(88.0),
                ));
            }
        });
    LaunchBuilder::desktop().with_cfg(config).launch(Window);
}

fn label(lang: Lang) -> &'static str {
    match lang {
        Lang::Ru => "RU",
        Lang::En => "EN",
        Lang::Tg => "TJ",
    }
}

fn name(lang: Lang) -> &'static str {
    match lang {
        Lang::Ru => "Русский",
        Lang::En => "Английский",
        Lang::Tg => "Таджикский",
    }
}

/// "1,35"
fn gigabytes(bytes: u64) -> String {
    format!("{:.2}", bytes as f64 / 1e9).replace('.', ",")
}

#[component]
fn Window() -> Element {
    let (remote, view) = use_hook(|| {
        let (tx, mut rx) = unbounded::<View>();
        let (remote, first) = app::start(data_dir(), move |v| {
            let _ = tx.unbounded_send(v);
        });
        let mut view = Signal::new(first);
        spawn(async move {
            while let Some(v) = rx.next().await {
                view.set(v);
            }
        });
        (remote, view)
    });
    let send = use_callback(move |c: Command| {
        remote.send(c);
        focus::give_back();
    });

    let shortcut = use_hotkey(send);
    let mut taken = use_signal(|| false);
    use_hook(|| {
        taken.set(!shortcut.set(hotkey::parse(&view.peek().hotkey)));
        let menu = Menu::new();
        let _ = menu.append_items(&[&MenuItem::with_id("show", "Показать окно", true, None), &MenuItem::with_id("quit", "Выйти", true, None)]);
        init_tray_icon(menu, None);
    });
    use_tray_menu_event_handler(move |event| match event.id().0.as_str() {
        "show" => window().set_visible(true),
        "quit" => std::process::exit(0),
        _ => {}
    });

    let v = view();
    let settings_open = use_signal(|| false);
    rsx! {
        div { class: "flex flex-col h-full border",
            Header { settings_open }
            if settings_open() {
                HotkeySetting { current: v.hotkey, shortcut, taken, send }
            } else {
                Recorder { view: v.clone(), send }
                if taken() {
                    p { class: "px-4 pb-2 text-xs text-destructive", role: "alert", "Сочетание клавиш занято другой программой. Выберите другое в настройках." }
                }
                Said { view: v.clone(), send }
                Choices { view: v, send }
            }
        }
    }
}

#[component]
fn Header(settings_open: Signal<bool>) -> Element {
    let action = if settings_open() { "Назад" } else { "Настройки" };
    rsx! {
        div {
            class: "flex items-center justify-between pl-4 pr-2 pt-2 shrink-0",
            onmousedown: move |_| window().drag(),
            span { class: "text-xs font-medium text-muted-foreground", if settings_open() { "Настройки" } else { "Диктовка" } }
            div { class: "flex gap-1", onmousedown: move |e| e.stop_propagation(),
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::IconXs,
                    class: "text-muted-foreground",
                    title: action,
                    aria_label: action,
                    onclick: move |_| settings_open.toggle(),
                    if settings_open() { ArrowLeft {} } else { Settings {} }
                }
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::IconXs,
                    class: "text-muted-foreground",
                    title: "Свернуть в трей",
                    aria_label: "Свернуть в трей",
                    onclick: move |_| window().set_visible(false),
                    Minus {}
                }
            }
        }
    }
}

#[component]
fn Recorder(view: View, send: Callback<Command>) -> Element {
    let listening = view.phase == Phase::Listening;
    let busy = matches!(view.phase, Phase::Loading | Phase::Finishing | Phase::Translating);
    let status = match view.phase {
        Phase::Loading => "Готовлюсь…".to_string(),
        Phase::Idle => "Нажмите и говорите".to_string(),
        Phase::Listening => format!("Слушаю  {}:{:02}", view.seconds / 60, view.seconds % 60),
        Phase::Finishing => "Распознаю…".to_string(),
        Phase::Translating => "Перевожу…".to_string(),
    };
    let action = if listening { "Остановить и вставить текст" } else { "Начать запись" };
    let ring = format!("transform: scale({:.3})", 1.0 + view.level * 0.35);
    let keys = hotkey::labels(&hotkey::parse(&view.hotkey));

    rsx! {
        div { class: "flex items-center gap-4 px-4 py-2 shrink-0",
            div { class: "relative size-14 shrink-0",
                if listening {
                    div { class: "absolute inset-0 rounded-full bg-destructive/25 transition-transform duration-100", style: "{ring}" }
                }
                Button {
                    variant: if listening { ButtonVariant::Destructive } else { ButtonVariant::Default },
                    class: "relative size-14 rounded-full [&_svg:not([class*='size-'])]:size-6",
                    disabled: busy,
                    title: action,
                    aria_label: action,
                    onclick: move |_| send(Command::Toggle),
                    if busy {
                        Spinner { class: "size-6" }
                    } else if listening {
                        Square { class: "size-5 fill-current" }
                    } else {
                        Mic {}
                    }
                }
            }
            div { class: "flex flex-col gap-1.5 min-w-0",
                span { class: "text-base font-semibold tabular-nums whitespace-pre", "{status}" }
                div { class: "flex items-center gap-1",
                    for key in keys {
                        Kbd { "{key}" }
                    }
                }
            }
        }
    }
}

#[component]
fn Said(view: View, send: Callback<Command>) -> Element {
    let has_text = !view.text.is_empty() && view.phase != Phase::Listening;
    let mut copied = use_signal(|| false);
    rsx! {
        div { class: "relative flex-1 min-h-0 mx-4 mb-3 rounded-lg border bg-card",
            // reversed, so that it stays scrolled to the newest words
            div { class: "flex flex-col-reverse h-full overflow-y-auto px-3 py-2 text-sm leading-relaxed",
                div { class: "mb-auto flex flex-col gap-2 select-text",
                    if let Some(notice) = &view.notice {
                        p { class: "text-destructive", role: "alert", "{notice}" }
                    }
                    if !view.translated.is_empty() {
                        p { class: "whitespace-pre-wrap pr-8", "{view.translated}" }
                    }
                    if !view.text.is_empty() {
                        p {
                            class: if view.translated.is_empty() { "whitespace-pre-wrap pr-8" } else { "whitespace-pre-wrap pr-8 text-muted-foreground" },
                            "{view.text}"
                        }
                    } else if view.notice.is_none() {
                        p { class: "text-muted-foreground", "Текст появится здесь и там, где стоит курсор." }
                    }
                }
            }
            if has_text {
                Button {
                    variant: ButtonVariant::Secondary,
                    size: ButtonSize::IconXs,
                    class: "absolute top-2 right-2",
                    title: "Копировать",
                    aria_label: "Копировать",
                    onclick: move |_| {
                        send(Command::Copy);
                        copied.set(true);
                        spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                            copied.set(false);
                        });
                    },
                    if copied() { icons::Check {} } else { Copy {} }
                }
            }
        }
    }
}

#[component]
fn Choices(view: View, send: Callback<Command>) -> Element {
    let idle = view.phase == Phase::Idle;
    rsx! {
        div { class: "flex items-center gap-2 px-4 pb-4 h-13 shrink-0",
            ToggleGroup { variant: ToggleGroupVariant::Outline, spacing: 0,
                for lang in [Lang::Ru, Lang::En, Lang::Tg] {
                    ToggleGroupItem {
                        key: "{lang.code()}",
                        class: "px-3",
                        title: "Говорю на языке: {name(lang)}",
                        pressed: view.lang == lang,
                        disabled: !idle,
                        onclick: move |_| send(Command::SetLang(lang)),
                        "{label(lang)}"
                    }
                }
            }
            match view.translation {
                Translation::Off if !Translator::BUILT => rsx! {},
                Translation::Off => rsx! {
                    Button {
                        variant: ButtonVariant::Outline,
                        class: "flex-1 px-2",
                        title: "Перевод работает без интернета. Модель скачивается один раз",
                        onclick: move |_| send(Command::EnableTranslation),
                        Languages {}
                        if TRANSLATION_MODEL.installed(&data_dir()).is_some() {
                            "Включить перевод"
                        } else {
                            "Включить перевод · {gigabytes(TRANSLATION_MODEL.size)} ГБ"
                        }
                    }
                },
                Translation::Downloading(done) => rsx! {
                    div { class: "flex flex-1 items-center gap-2 min-w-0",
                        div { class: "flex flex-col flex-1 gap-1.5",
                            span { class: "text-xs text-muted-foreground tabular-nums",
                                if done >= TRANSLATION_MODEL.size {
                                    "Проверяю файл…"
                                } else {
                                    "Скачиваю: {gigabytes(done)} из {gigabytes(TRANSLATION_MODEL.size)} ГБ"
                                }
                            }
                            Progress { value: done as f64, max: TRANSLATION_MODEL.size as f64 }
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::IconSm,
                            title: "Остановить загрузку",
                            aria_label: "Остановить загрузку",
                            onclick: move |_| send(Command::CancelDownload),
                            X {}
                        }
                    }
                },
                Translation::Loading => rsx! {
                    span { class: "flex items-center gap-2 text-sm text-muted-foreground", Spinner {} "Запускаю перевод…" }
                },
                Translation::On => rsx! {
                    ArrowRight { class: "size-4 text-muted-foreground shrink-0" }
                    ToggleGroup { variant: ToggleGroupVariant::Outline, spacing: 0,
                        ToggleGroupItem {
                            class: "px-3",
                            title: "Вставлять то, что сказано, без перевода",
                            pressed: view.target.is_none(),
                            onclick: move |_| send(Command::SetTarget(None)),
                            "Нет"
                        }
                        for lang in view.lang.targets().iter().copied() {
                            ToggleGroupItem {
                                key: "{lang.code()}",
                                class: "px-3",
                                title: "Переводить на язык: {name(lang)}",
                                pressed: view.target == Some(lang),
                                onclick: move |_| send(Command::SetTarget(Some(lang))),
                                "{label(lang)}"
                            }
                        }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::IconSm,
                        class: "ml-auto text-muted-foreground",
                        title: "Выключить перевод и освободить память",
                        aria_label: "Выключить перевод",
                        onclick: move |_| send(Command::DisableTranslation),
                        X {}
                    }
                },
            }
        }
    }
}
