export type Lang = 'ru' | 'en';

const translations = {
  ru: {
    app_title: 'Noctilun',
    active_mode: 'Активный режим',
    lite_mode: 'Экономичный режим (Lite)',
    hidden_mode: 'Фоновый режим (Hidden)',
    nav_chats: 'Чаты',
    nav_profile: 'Профиль',
    nav_stats: 'Статистика',
    nav_plugins: 'Плагины',
    nav_settings: 'Настройки',
    nav_demo: 'Компоненты & Демо',
    theme_system: 'Системная',
    theme_light: 'Светлая',
    theme_dark: 'Тёмная',
    dev_panel_title: 'Управление режимами UI',
    dev_mode_desc: 'Принудительное переключение для проверки ресурсов и оптимизаций',
    btn_force_active: 'Включить Active',
    btn_force_lite: 'Включить Lite',
    btn_force_hidden: 'Уничтожить в Трей',
    online: 'В сети',
    offline: 'Не в сети',
    search_placeholder: 'Поиск диалогов или покупателей...',
    unread: 'Непрочитано',
    balance: 'Баланс',
    sales_chart_title: 'Динамика продаж (7 дней)',
  },
  en: {
    app_title: 'Noctilun',
    active_mode: 'Active Mode',
    lite_mode: 'Lite Mode (Battery Saver)',
    hidden_mode: 'Hidden Mode (Background)',
    nav_chats: 'Chats',
    nav_profile: 'Profile',
    nav_stats: 'Analytics',
    nav_plugins: 'Plugins',
    nav_settings: 'Settings',
    nav_demo: 'Components & Demo',
    theme_system: 'System',
    theme_light: 'Light',
    theme_dark: 'Dark',
    dev_panel_title: 'UI Mode Controller',
    dev_mode_desc: 'Force mode to inspect memory, paint cycles, and scheduler',
    btn_force_active: 'Force Active',
    btn_force_lite: 'Force Lite',
    btn_force_hidden: 'Destroy to Tray',
    online: 'Online',
    offline: 'Offline',
    search_placeholder: 'Search chats or buyers...',
    unread: 'Unread',
    balance: 'Balance',
    sales_chart_title: 'Sales Trend (7 Days)',
  },
} as const;

class I18nStore {
  currentLang = $state<Lang>('ru');

  t(key: keyof (typeof translations)['ru']): string {
    return translations[this.currentLang][key] || key;
  }

  setLang(lang: Lang) {
    this.currentLang = lang;
  }
}

export const i18n = new I18nStore();
