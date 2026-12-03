use foxen_core::{ModeAction, ModeConfig, ModeMachine, UiMode, WindowSignal};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// Tauri runtime adapter for foxen-core's pure ModeMachine.
#[derive(Clone)]
pub struct ModeAdapter {
    machine: Arc<Mutex<ModeMachine>>,
}

impl ModeAdapter {
    pub fn new(initial_mode: UiMode, config: ModeConfig) -> Self {
        Self {
            machine: Arc::new(Mutex::new(ModeMachine::new(initial_mode, config))),
        }
    }

    pub fn current_mode(&self) -> UiMode {
        self.machine.lock().unwrap().current_mode()
    }

    pub fn handle_signal(&self, app: &AppHandle, signal: WindowSignal) {
        let actions = {
            let mut machine = self.machine.lock().unwrap();
            machine.handle_signal(signal, Instant::now())
        };
        self.execute_actions(app, actions);
    }

    pub fn tick(&self, app: &AppHandle) {
        let actions = {
            let mut machine = self.machine.lock().unwrap();
            machine.tick(Instant::now())
        };
        self.execute_actions(app, actions);
    }

    pub fn force_mode(&self, app: &AppHandle, mode: UiMode) {
        let actions = {
            let mut machine = self.machine.lock().unwrap();
            machine.force_mode(mode)
        };
        self.execute_actions(app, actions);
    }

    fn execute_actions(&self, app: &AppHandle, actions: Vec<ModeAction>) {
        for action in actions {
            match action {
                ModeAction::EmitMode(mode) => {
                    tracing::info!("Mode changed to: {:?}", mode);
                    let _ = app.emit("ui://mode", serde_json::to_value(mode).unwrap_or_default());

                    if let Some(tray) = app.tray_by_id("main-tray") {
                        let tooltip = match mode {
                            UiMode::Active => "Noctilun (Активен)",
                            UiMode::Lite => "Noctilun (Энергосбережение)",
                            UiMode::Hidden => "Noctilun (Фоновый режим)",
                        };
                        let _ = tray.set_tooltip(Some(tooltip));
                    }

                    // Apply window-vibrancy in Active mode if theme is glass, remove in Lite
                    if let Some(window) = app.get_webview_window("main") {
                        self.apply_vibrancy(app, &window, mode);
                    }
                }
                ModeAction::CreateWindow => {
                    tracing::info!("Creating main window on demand");
                    let _ = crate::window_manager::create_main_window(app);
                }
                ModeAction::DestroyWindow => {
                    tracing::info!("Destroying main window to completely free WebView2");
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.destroy();
                    }
                }
                ModeAction::ExitApp => {
                    app.exit(0);
                }
            }
        }
    }

    fn apply_vibrancy(&self, app: &AppHandle, window: &WebviewWindow, mode: UiMode) {
        #[cfg(target_os = "windows")]
        {
            let (is_glass, is_dark) = if let Some(storage) = app.try_state::<foxen_core::Storage>() {
                if let Ok(settings) = storage.get_settings() {
                    (
                        settings.theme == foxen_core::ThemeSetting::Glass,
                        settings.theme != foxen_core::ThemeSetting::Light,
                    )
                } else {
                    (false, true)
                }
            } else {
                (false, true)
            };

            match mode {
                UiMode::Active => {
                    if is_glass {
                        crate::vibrancy::windows::apply_acrylic_blur(window);
                    } else {
                        crate::vibrancy::windows::clear_effects(window, is_dark);
                    }
                }
                UiMode::Lite | UiMode::Hidden => {
                    crate::vibrancy::windows::clear_effects(window, is_dark);
                }
            }
        }
    }
}
