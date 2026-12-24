//! DeepLomat: окно, значок в трее, горячая клавиша и команды, которые вызывает интерфейс.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod error;
mod keys;
mod language;
mod provider;
mod settings;
mod translate;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, State, WindowEvent,
    async_runtime::spawn_blocking,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::{PageLoadEvent, WebviewWindowBuilder},
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;

use crate::{
    error::Error,
    language::Language,
    provider::{Client, Provider},
    settings::Settings,
    translate::{Choice, Spot, Translation},
};

/// С этим флагом программу запускает система: окно не показываем, сидим в трее.
const HIDDEN: &str = "--hidden";

struct App {
    http: reqwest::Client,
    file: PathBuf,
    settings: Mutex<Settings>,
    /// Ключи, которые уже прочитали: чтобы не дёргать системное хранилище на каждый перевод.
    keys: Mutex<HashMap<Provider, String>>,
    /// Почему при запуске не удалось занять горячую клавишу.
    hotkey_error: Mutex<Option<String>>,
    /// Когда окно потеряло фокус. `None` — оно в фокусе.
    blurred: Mutex<Option<Instant>>,
}

impl App {
    fn settings(&self) -> MutexGuard<'_, Settings> {
        self.settings.lock().unwrap()
    }

    fn save(&self, settings: Settings) -> Result<(), String> {
        settings
            .save(&self.file)
            .map_err(|e| format!("Не получилось сохранить настройки: {e}"))?;
        *self.settings() = settings;
        Ok(())
    }

    fn client(&self, provider: Provider, key: String) -> Client {
        let settings = self.settings();
        Client {
            http: self.http.clone(),
            provider,
            base: settings.base(provider).to_owned(),
            key,
            model: settings.model(provider).to_owned(),
        }
    }

    /// Подключение к `provider` с сохранённым ключом.
    async fn connect(&self, provider: Provider) -> Result<Client, Error> {
        if !provider.needs_key() {
            return Ok(self.client(provider, String::new()));
        }
        let known = self.keys.lock().unwrap().get(&provider).cloned();
        let key = match known {
            Some(key) => key,
            None => {
                let key = blocking(move || keys::load(provider)).await?;
                self.keys.lock().unwrap().insert(provider, key.clone());
                key
            }
        };
        Ok(self.client(provider, key))
    }
}

/// Системное хранилище может ждать ответа человека, поэтому ему отдельный поток.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    spawn_blocking(work)
        .await
        .map_err(|error| Error::retry(error.to_string()))?
}

// Команды для интерфейса

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    settings: Settings,
    default_models: HashMap<Provider, &'static str>,
    languages: &'static [Language],
    hotkey_error: Option<String>,
    autostart: bool,
    mac: bool,
}

/// Всё, что нужно окну при запуске.
#[tauri::command]
fn start(handle: AppHandle, app: State<'_, App>) -> Start {
    let all = [
        Provider::Gemini,
        Provider::OpenAi,
        Provider::Claude,
        Provider::Ollama,
    ];
    Start {
        settings: app.settings().clone(),
        default_models: all
            .map(|provider| (provider, provider.default_model()))
            .into(),
        languages: language::ALL,
        hotkey_error: app.hotkey_error.lock().unwrap().clone(),
        autostart: handle.autolaunch().is_enabled().unwrap_or(false),
        mac: cfg!(target_os = "macos"),
    }
}

#[tauri::command]
fn save_settings(
    handle: AppHandle,
    app: State<'_, App>,
    mut settings: Settings,
) -> Result<(), String> {
    let old = app.settings().clone();
    // Какие ключи есть, знает только `save_key`.
    settings.connected = old.connected;
    if settings.hotkey != old.hotkey {
        if let Ok(shortcut) = old.hotkey.parse::<Shortcut>() {
            let _ = handle.global_shortcut().unregister(shortcut);
        }
        if let Err(error) = register_hotkey(&handle, &settings.hotkey) {
            let _ = register_hotkey(&handle, &old.hotkey);
            return Err(error);
        }
        *app.hotkey_error.lock().unwrap() = None;
    }
    app.save(settings)
}

/// Запускать ли программу вместе с системой.
#[tauri::command]
fn set_autostart(handle: AppHandle, on: bool) -> Result<(), String> {
    let autostart = handle.autolaunch();
    let result = if on {
        autostart.enable()
    } else {
        autostart.disable()
    };
    result.map_err(|error| format!("Не получилось изменить автозапуск: {error}"))
}

/// Проверяет ключ и сохраняет его. Пустой ключ — удалить. Возвращает список моделей.
#[tauri::command]
async fn save_key(
    app: State<'_, App>,
    provider: Provider,
    key: String,
) -> Result<Vec<String>, Error> {
    let key = key.trim().to_owned();
    if !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(Error::settings(
            "В ключе лишние символы. Скопируй его ещё раз целиком.",
        ));
    }

    let models = if key.is_empty() {
        blocking(move || keys::delete(provider)).await?;
        app.keys.lock().unwrap().remove(&provider);
        Vec::new()
    } else {
        let models = app.client(provider, key.clone()).models().await?;
        let copy = key.clone();
        blocking(move || keys::save(provider, &copy)).await?;
        app.keys.lock().unwrap().insert(provider, key.clone());
        models
    };

    let mut settings = app.settings().clone();
    if key.is_empty() {
        settings.connected.remove(&provider);
    } else {
        settings.connected.insert(provider);
    }
    app.save(settings).map_err(Error::settings)?;
    Ok(models)
}

#[tauri::command]
async fn models(app: State<'_, App>, provider: Provider) -> Result<Vec<String>, Error> {
    app.connect(provider).await?.models().await
}

#[tauri::command]
async fn translate(app: State<'_, App>, text: String) -> Result<Translation, Error> {
    let Settings {
        provider,
        from,
        to,
        second,
        ..
    } = app.settings().clone();
    let client = app.connect(provider).await?;
    if client.model.is_empty() {
        return Err(Error::settings("Не выбрана модель Ollama."));
    }
    translate::translate(&client, &text, &from, &to, &second).await
}

/// Другие варианты слова или предложения, по которому кликнули.
#[tauri::command]
async fn options(app: State<'_, App>, spot: Spot) -> Result<Vec<Choice>, Error> {
    let provider = app.settings().provider;
    translate::options(&app.connect(provider).await?, &spot).await
}

#[tauri::command]
fn copy(handle: AppHandle, text: String) -> Result<(), String> {
    handle
        .clipboard()
        .write_text(text)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn open_key_page(handle: AppHandle, provider: Provider) -> Result<(), String> {
    handle
        .opener()
        .open_url(provider.key_page(), None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn hide(handle: AppHandle) {
    hide_window(&handle);
}

// Окно, трей и горячая клавиша

fn show_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.show();
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit("shown", ());
    }
}

fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    // Прячем всё приложение, чтобы фокус вернулся туда, откуда человек пришёл.
    #[cfg(target_os = "macos")]
    let _ = app.hide();
}

fn toggle_window(app: &AppHandle) {
    let window = app.get_webview_window("main");
    let visible = window.is_some_and(|window| window.is_visible().unwrap_or(false));
    // В Linux горячая клавиша сама на миг уводит фокус, поэтому «только что в фокусе» тоже считается.
    let blurred = *app.state::<App>().blurred.lock().unwrap();
    let in_front = blurred.is_none_or(|since| since.elapsed() < Duration::from_millis(300));
    if visible && in_front {
        hide_window(app)
    } else {
        show_window(app)
    }
}

fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcut: Shortcut = hotkey
        .parse()
        .map_err(|_| "Такое сочетание не подойдёт. Выбери другое.".to_owned())?;
    app.global_shortcut()
        .register(shortcut)
        .map_err(|_| "Это сочетание уже занято другой программой. Выбери другое.".to_owned())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("open", "Открыть").build(app)?)
        .item(&MenuItemBuilder::with_id("settings", "Настройки").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("quit", "Выйти").build(app)?)
        .build()?;

    let tray = TrayIconBuilder::with_id("main");
    // В строке меню macOS значки одноцветные, система красит их сама.
    #[cfg(target_os = "macos")]
    let tray = tray.icon_templated(tauri::include_image!("icons/tray-mac.png"));
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(tauri::include_image!("icons/32x32.png"));

    tray.tooltip("DeepLomat")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "settings" => {
                show_window(app);
                let _ = app.emit("open-settings", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        // Должен идти первым: второй запуск просто показывает окно первого.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            // Живём в трее, без значка в Dock.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let file = app.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&file);
            let hotkey = settings.hotkey.clone();
            app.manage(App {
                http: reqwest::Client::builder()
                    .user_agent(concat!("DeepLomat/", env!("CARGO_PKG_VERSION")))
                    .build()?,
                file,
                settings: Mutex::new(settings),
                keys: Mutex::default(),
                hotkey_error: Mutex::default(),
                blurred: Mutex::default(),
            });
            let hotkey_error = register_hotkey(app.handle(), &hotkey).err();
            *app.state::<App>().hotkey_error.lock().unwrap() = hotkey_error;
            build_tray(app.handle())?;

            // Окно создаём последним: его страница сразу начинает звать команды.
            let window = &app.config().app.windows[0];
            WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
            Ok(())
        })
        // Окно показываем, когда страница готова: так оно не мигает белым.
        .on_page_load(|webview, page| {
            let hidden = std::env::args().any(|arg| arg == HIDDEN);
            if page.event() == PageLoadEvent::Finished && !hidden {
                show_window(webview.app_handle());
            }
        })
        .on_window_event(|window, event| match event {
            // Крестик прячет окно, а не закрывает программу: иначе горячая клавиша перестанет работать.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_window(window.app_handle());
            }
            WindowEvent::Focused(focused) => {
                let blurred = (!focused).then(Instant::now);
                *window.state::<App>().blurred.lock().unwrap() = blurred;
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            start,
            save_settings,
            set_autostart,
            save_key,
            models,
            translate,
            options,
            copy,
            open_key_page,
            hide,
        ])
        .build(tauri::generate_context!())
        .expect("не получилось запустить DeepLomat")
        .run(|_app, _event| {
            // Повторный клик по программе в «Программах».
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_window(_app);
            }
        });
}
