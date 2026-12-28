# Tiny Dictation

Нажали кнопку, сказали, и текст появился там, где стоит курсор. Русский, английский и таджикский, без интернета. Для Windows 10/11 и macOS 11+.

## Как пользоваться
1. Поставьте курсор туда, где нужен текст.
2. Нажмите кнопку с микрофоном или `Ctrl+Shift+Пробел` (на маке `Cmd+Shift+Пробел`) и говорите.
3. Нажмите ещё раз. Текст вставится, а в окне останется копия.

Клавишу записи можно поменять: шестерёнка → «Изменить» → нажмите своё сочетание или одну клавишу, например F8.

Язык речи выбирается внизу: RU, EN или TJ. За одну запись распознаётся один язык.

**Перевод** пока не включён в сборку: таджикский → русский ещё теряет смысл.

Звук не сохраняется и никуда не отправляется. Интернет не нужен.

## Сборка
**Windows:** нужны [Rust](https://rustup.rs) и Visual Studio Build Tools 2022 с компонентом «C++». Затем `scripts\build-windows.ps1`, результат: `dist\TinyDictation.exe`.

**macOS:** нужны `xcode-select --install` и [Rust](https://rustup.rs). Затем `scripts/build-mac.sh`, результат: `dist/TinyDictation.dmg`. При первом запуске разрешите доступ к микрофону, а в «Настройки → Конфиденциальность и безопасность → Универсальный доступ» включите Tiny Dictation, иначе программа не сможет вставлять текст.

**Стили:** после изменения классов в `src/ui` пересоберите `assets/app.css`:
`npm i --no-save tailwindcss@4 @tailwindcss/cli@4 && npx tailwindcss -i assets/style.css -o assets/app.css --minify`

**Тесты:** `cargo test --release`. 

**Перевод (в разработке):** `cargo build --release --features translation`. Дополнительно нужны CMake и Clang (`LIBCLANG_PATH`), проверка в `tests/translation.rs`.

## Из чего сделано
[TinyASR](https://github.com/dkaraush/tinyasr) (GPL-3.0-or-later, копия в `vendor/tinyasr`), [Dioxus](https://dioxuslabs.com), компоненты [Rust UI](https://rust-ui.com) (MIT).

Лицензия программы: GPL-3.0-or-later. Если раздаёте программу, открывайте и её код.
