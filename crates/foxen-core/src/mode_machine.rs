use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Current operational mode of the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    /// Window is visible, interactive, and focused.
    /// Full visuals, live animations, Mica/Acrylic, real-time event streaming.
    Active,
    /// Window is minimized, unfocused, or obscured.
    /// Flat background, disabled transitions/animations, throttled JS timers, low memory mode.
    Lite,
    /// Window is completely closed into tray and destroyed.
    /// Zero WebView2 processes. Rust core and tray only.
    Hidden,
}

/// Incoming signals from the operating system or window lifecycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowSignal {
    /// Window gained or lost focus.
    FocusChanged(bool),
    /// Window minimized or restored.
    MinimizeChanged(bool),
    /// User or system requested window close.
    CloseRequested,
    /// Native window was created/shown.
    WindowCreated,
    /// Native window was destroyed.
    WindowDestroyed,
}

/// Action produced by the state machine for the host runtime to execute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeAction {
    /// Notify UI and system about mode change.
    EmitMode(UiMode),
    /// Re-create the native webview window.
    CreateWindow,
    /// Destroy the native webview window to free all WebView2 resources.
    DestroyWindow,
    /// Request application shutdown.
    ExitApp,
}

/// Configuration for mode transitions and delays.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeConfig {
    /// Debounce duration before committing state transitions (e.g., 300 ms).
    pub debounce_duration: Duration,
    /// Delay after losing focus before transitioning from Active to Lite (e.g., 5000 ms).
    pub unfocus_to_lite_delay: Duration,
    /// Whether closing the window destroys it into the tray instead of exiting.
    pub close_to_tray: bool,
    /// Optional timeout to automatically destroy a minimized window into tray.
    pub auto_hide_minimized_timeout: Option<Duration>,
}

impl Default for ModeConfig {
    fn default() -> Self {
        Self {
            debounce_duration: Duration::from_millis(300),
            unfocus_to_lite_delay: Duration::from_millis(5000),
            close_to_tray: true,
            auto_hide_minimized_timeout: None,
        }
    }
}

/// Pure finite-state machine governing window modes and resource states.
#[derive(Debug)]
pub struct ModeMachine {
    current_mode: UiMode,
    target_mode: UiMode,
    is_focused: bool,
    is_minimized: bool,
    window_exists: bool,
    focus_lost_at: Option<Instant>,
    target_pending_since: Option<Instant>,
    config: ModeConfig,
}

impl ModeMachine {
    pub fn new(initial_mode: UiMode, config: ModeConfig) -> Self {
        let window_exists = initial_mode != UiMode::Hidden;
        let is_focused = initial_mode == UiMode::Active;
        Self {
            current_mode: initial_mode,
            target_mode: initial_mode,
            is_focused,
            is_minimized: false,
            window_exists,
            focus_lost_at: None,
            target_pending_since: None,
            config,
        }
    }

    pub fn current_mode(&self) -> UiMode {
        self.current_mode
    }

    pub fn target_mode(&self) -> UiMode {
        self.target_mode
    }

    pub fn is_window_alive(&self) -> bool {
        self.window_exists
    }

    pub fn config(&self) -> &ModeConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: ModeConfig) {
        self.config = config;
    }

    /// Process an incoming window signal at a specific point in time.
    pub fn handle_signal(&mut self, signal: WindowSignal, now: Instant) -> Vec<ModeAction> {
        let mut actions = Vec::new();

        match signal {
            WindowSignal::WindowCreated => {
                self.window_exists = true;
                self.is_focused = true;
                self.is_minimized = false;
                self.focus_lost_at = None;
                self.current_mode = UiMode::Active;
                self.target_mode = UiMode::Active;
                self.target_pending_since = None;
                actions.push(ModeAction::EmitMode(UiMode::Active));
            }
            WindowSignal::WindowDestroyed => {
                self.window_exists = false;
                self.is_focused = false;
                self.is_minimized = false;
                self.focus_lost_at = None;
                self.current_mode = UiMode::Hidden;
                self.target_mode = UiMode::Hidden;
                self.target_pending_since = None;
                actions.push(ModeAction::EmitMode(UiMode::Hidden));
            }
            WindowSignal::CloseRequested => {
                if self.config.close_to_tray {
                    actions.push(ModeAction::DestroyWindow);
                    self.current_mode = UiMode::Hidden;
                    self.target_mode = UiMode::Hidden;
                    self.window_exists = false;
                    self.target_pending_since = None;
                    actions.push(ModeAction::EmitMode(UiMode::Hidden));
                } else {
                    actions.push(ModeAction::ExitApp);
                }
            }
            WindowSignal::MinimizeChanged(minimized) => {
                self.is_minimized = minimized;
                if minimized {
                    self.is_focused = false;
                    self.schedule_target(UiMode::Lite, now);
                } else if self.is_focused {
                    self.schedule_target(UiMode::Active, now);
                } else {
                    self.schedule_target(UiMode::Lite, now);
                }
            }
            WindowSignal::FocusChanged(focused) => {
                self.is_focused = focused;
                if focused {
                    self.focus_lost_at = None;
                    if !self.is_minimized && self.window_exists {
                        self.schedule_target(UiMode::Active, now);
                    }
                } else {
                    self.focus_lost_at = Some(now);
                }
            }
        }

        actions.extend(self.check_transitions(now));
        actions
    }

    /// Advance time to process delayed transitions (debounce, unfocus timer).
    pub fn tick(&mut self, now: Instant) -> Vec<ModeAction> {
        if self.window_exists && !self.is_focused && self.current_mode == UiMode::Active {
            if let Some(lost_at) = self.focus_lost_at {
                if now.duration_since(lost_at) >= self.config.unfocus_to_lite_delay {
                    self.schedule_target(UiMode::Lite, now);
                }
            }
        }

        self.check_transitions(now)
    }

    /// Manually force a UI mode (used by dev panel or tray actions).
    pub fn force_mode(&mut self, mode: UiMode) -> Vec<ModeAction> {
        let mut actions = Vec::new();
        match mode {
            UiMode::Hidden => {
                if self.window_exists {
                    actions.push(ModeAction::DestroyWindow);
                }
                self.current_mode = UiMode::Hidden;
                self.target_mode = UiMode::Hidden;
                self.window_exists = false;
                actions.push(ModeAction::EmitMode(UiMode::Hidden));
            }
            UiMode::Active | UiMode::Lite => {
                if !self.window_exists {
                    actions.push(ModeAction::CreateWindow);
                    self.window_exists = true;
                }
                self.current_mode = mode;
                self.target_mode = mode;
                self.target_pending_since = None;
                actions.push(ModeAction::EmitMode(mode));
            }
        }
        actions
    }

    fn schedule_target(&mut self, target: UiMode, now: Instant) {
        if self.target_mode != target {
            self.target_mode = target;
            self.target_pending_since = Some(now);
        }
    }

    fn check_transitions(&mut self, now: Instant) -> Vec<ModeAction> {
        let mut actions = Vec::new();
        if let Some(pending_since) = self.target_pending_since {
            if now.duration_since(pending_since) >= self.config.debounce_duration {
                if self.current_mode != self.target_mode {
                    self.current_mode = self.target_mode;
                    actions.push(ModeAction::EmitMode(self.current_mode));
                }
                self.target_pending_since = None;
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let machine = ModeMachine::new(UiMode::Hidden, ModeConfig::default());
        assert_eq!(machine.current_mode(), UiMode::Hidden);
        assert!(!machine.is_window_alive());
    }

    #[test]
    fn test_window_created_becomes_active() {
        let mut machine = ModeMachine::new(UiMode::Hidden, ModeConfig::default());
        let now = Instant::now();

        let actions = machine.handle_signal(WindowSignal::WindowCreated, now);
        assert!(machine.is_window_alive());
        assert_eq!(machine.current_mode(), UiMode::Active);
        assert_eq!(actions, vec![ModeAction::EmitMode(UiMode::Active)]);
    }

    #[test]
    fn test_unfocus_transitions_to_lite_after_delay() {
        let mut machine = ModeMachine::new(UiMode::Active, ModeConfig::default());
        let now = Instant::now();

        // Window loses focus
        machine.handle_signal(WindowSignal::FocusChanged(false), now);
        assert_eq!(machine.current_mode(), UiMode::Active);

        // Advance 2 seconds (less than 5s delay)
        let now_2s = now + Duration::from_secs(2);
        machine.tick(now_2s);
        assert_eq!(machine.current_mode(), UiMode::Active);

        // Advance past 5s delay
        let now_6s = now + Duration::from_secs(6);
        machine.tick(now_6s);
        assert_eq!(machine.target_mode(), UiMode::Lite);

        // Debounce commits the transition
        let now_debounced = now_6s + Duration::from_millis(350);
        let actions = machine.tick(now_debounced);
        assert_eq!(machine.current_mode(), UiMode::Lite);
        assert_eq!(actions, vec![ModeAction::EmitMode(UiMode::Lite)]);
    }

    #[test]
    fn test_close_requested_destroys_window_to_hidden() {
        let mut machine = ModeMachine::new(UiMode::Active, ModeConfig::default());
        let now = Instant::now();

        let actions = machine.handle_signal(WindowSignal::CloseRequested, now);
        assert_eq!(
            actions,
            vec![
                ModeAction::DestroyWindow,
                ModeAction::EmitMode(UiMode::Hidden)
            ]
        );
        assert_eq!(machine.current_mode(), UiMode::Hidden);
        assert!(!machine.is_window_alive());
    }

    #[test]
    fn test_force_mode() {
        let mut machine = ModeMachine::new(UiMode::Active, ModeConfig::default());
        let actions = machine.force_mode(UiMode::Lite);
        assert_eq!(machine.current_mode(), UiMode::Lite);
        assert_eq!(actions, vec![ModeAction::EmitMode(UiMode::Lite)]);

        let hide_actions = machine.force_mode(UiMode::Hidden);
        assert_eq!(machine.current_mode(), UiMode::Hidden);
        assert_eq!(
            hide_actions,
            vec![
                ModeAction::DestroyWindow,
                ModeAction::EmitMode(UiMode::Hidden)
            ]
        );
    }
}
