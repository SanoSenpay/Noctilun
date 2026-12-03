use crate::settings::LanguageSetting;

pub struct NativeI18n;

impl NativeI18n {
    pub fn tray_open(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Открыть Noctilun",
            LanguageSetting::En => "Open Noctilun",
        }
    }

    pub fn tray_exit(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Выход",
            LanguageSetting::En => "Exit",
        }
    }

    pub fn tray_mode_active(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Режим: Активный",
            LanguageSetting::En => "Mode: Active",
        }
    }

    pub fn tray_mode_lite(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Режим: Экономичный",
            LanguageSetting::En => "Mode: Lite",
        }
    }

    pub fn tray_mode_hidden(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Режим: Фоновый (без WebView)",
            LanguageSetting::En => "Mode: Hidden (no WebView)",
        }
    }

    pub fn notification_new_message(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Новое сообщение",
            LanguageSetting::En => "New Message",
        }
    }

    pub fn notification_new_order(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Новый заказ!",
            LanguageSetting::En => "New Order!",
        }
    }

    pub fn notification_background_running(lang: LanguageSetting) -> &'static str {
        match lang {
            LanguageSetting::Ru => "Приложение работает в фоновом режиме",
            LanguageSetting::En => "Application is running in the background",
        }
    }
}
