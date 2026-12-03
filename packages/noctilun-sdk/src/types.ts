export type PermissionCode =
  | 'chat.read'
  | 'chat.read.all'
  | 'chat.draft'
  | 'chat.send'
  | 'orders.read'
  | 'orders.action'
  | 'storage'
  | 'storage.plugin'
  | 'notifications'
  | 'notify'
  | 'ai.complete'
  | 'ai.infer'
  | 'kb.read'
  | 'kb.write'
  | 'ui.settings'
  | 'ui.sidebar'
  | 'ui.custom_page'
  | 'ui.overlay'
  | 'app.floating_overlay'
  | 'ui.theme'
  | 'shortcuts.global'
  | 'hotkey'
  | (string & {});

export type ThemeTokenName =
  | '--color-accent'
  | '--color-accent-hover'
  | '--color-accent-text'
  | '--color-accent-border'
  | '--color-accent-subtle'
  | '--color-accent-surface'
  | '--bg-window'
  | '--bg-sidebar'
  | '--bg-sidebar-solid'
  | '--bg-card'
  | '--bg-surface'
  | '--bg-elevated'
  | '--bg-input'
  | '--text-primary'
  | '--text-secondary'
  | '--text-muted'
  | '--text-tertiary'
  | '--border-divider'
  | '--border-hover'
  | '--border-subtle'
  | '--color-success'
  | '--color-warning'
  | '--color-danger'
  | '--font-family'
  | '--font-mono';

export type ThemeTokens = Partial<Record<ThemeTokenName, string>>;

export interface PluginManifestV2 {
  manifest_version: 2;
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  license?: string;
  homepage_url?: string;
  icon?: string;
  api_version: string;
  min_app_version: string;
  entry: string;
  slots?: string[];
  ui?: {
    sidebar?: {
      label: string;
      icon?: string;
      position?: string;
      badge_color?: string;
    };
    custom_page?: string;
    custom_csp?: string;
    theme?: ThemeTokens;
  };
  permissions?: {
    required?: PermissionCode[];
    optional?: PermissionCode[];
    network?: `https://${string}`[];
  };
  permission_reasons?: Record<string, string>;
}

export type WidgetType =
  | 'input'
  | 'textarea'
  | 'toggle'
  | 'select'
  | 'slider'
  | 'color_picker'
  | 'key_value_table'
  | 'button'
  | 'card'
  | 'row'
  | 'column'
  | 'tabs'
  | 'heading'
  | 'text'
  | 'markdown'
  | 'badge'
  | 'divider'
  | 'progress';

export interface BaseWidgetOptions<T = any> {
  id?: string;
  label?: string;
  description?: string;
  value?: T;
  default?: T;
  defaultValue?: T;
  error?: string | null;
  disabled?: boolean;
  visible?: boolean;
  validate?: (value: T) => string | null | undefined;
  onInput?: (value: T, widget: WidgetHandle<T>, menu: SettingMenuHandle) => void;
  onChange?: (value: T, widget: WidgetHandle<T>, menu: SettingMenuHandle) => void;
  onSubmit?: (value: T, widget: WidgetHandle<T>, menu: SettingMenuHandle) => void;
  onClick?: (widget: WidgetHandle<T>, menu: SettingMenuHandle) => void;
}

export interface TextInputOptions extends BaseWidgetOptions<string> {
  multiline?: boolean;
  password?: boolean;
  rows?: number;
  maxLength?: number;
  placeholder?: string;
  inputType?: string;
}

export interface NumberInputOptions extends BaseWidgetOptions<number> {
  min?: number;
  max?: number;
  step?: number;
  placeholder?: string;
}

export interface SelectOption {
  label: string;
  value: string;
}

export interface SelectOptions extends BaseWidgetOptions<string> {
  options: SelectOption[];
}

export interface SliderOptions extends BaseWidgetOptions<number> {
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
}

export interface KeyValueRow {
  key: string;
  value: string;
}

export interface KeyValueTableOptions extends BaseWidgetOptions<KeyValueRow[]> {
  keyPlaceholder?: string;
  valuePlaceholder?: string;
}

export interface ButtonOptions extends BaseWidgetOptions<void> {
  text?: string;
  variant?: 'primary' | 'secondary' | 'danger';
}

export interface CardOptions extends BaseWidgetOptions<void> {
  title?: string;
  subtitle?: string;
  children?: WidgetHandle[];
}

export interface RowOptions extends BaseWidgetOptions<void> {
  gap?: number;
  align?: string;
  justify?: 'start' | 'center' | 'end' | 'between';
  wrap?: boolean;
  children?: WidgetHandle[];
}

export interface ColumnOptions extends BaseWidgetOptions<void> {
  gap?: number;
  children?: WidgetHandle[];
}

export interface WidgetHandle<T = any> {
  id: string;
  type: WidgetType;
  add(item: WidgetHandle | WidgetHandle[]): WidgetHandle<T>;
  getValue(): T;
  setValue(val: T): WidgetHandle<T>;
  setError(msg: string | null): WidgetHandle<T>;
  setDisabled(flag: boolean): WidgetHandle<T>;
  setVisible(flag: boolean): WidgetHandle<T>;
  setLabel(text: string): WidgetHandle<T>;
  setDescription(text: string): WidgetHandle<T>;
  setText(text: string): WidgetHandle<T>;
  setOptions(options: SelectOption[]): WidgetHandle<T>;
  setProgress(val: number): WidgetHandle<T>;
  toJSON(): Record<string, any>;
}

export interface SettingTabHandle {
  id: string;
  label: string;
  icon?: string;
  add(item: WidgetHandle | WidgetHandle[]): SettingTabHandle;
}

export interface SettingMenuOptions {
  title?: string;
  description?: string;
  width?: number;
  tabs?: boolean;
  onSave?: (values: Record<string, any>, menu: SettingMenuHandle) => void;
  onReset?: (menu: SettingMenuHandle) => void;
}

export interface SettingMenuHandle {
  title: string;
  description: string;
  width: number;
  addTab(opts: { id?: string; label: string; icon?: string }): SettingTabHandle;
  add(item: WidgetHandle | WidgetHandle[]): SettingMenuHandle;
  getValues(): Record<string, any>;
  setValues(values: Record<string, any>): SettingMenuHandle;
  toSchema(): Record<string, any>;
  commit(): string;
}

export interface OverlayOptions {
  title?: string;
  page?: string;
  html?: string;
  width?: number;
  height?: number;
}

export interface CustomPageOptions {
  title?: string;
  subtitle?: string;
  page?: string;
  sidebar?: {
    label: string;
    icon?: string;
    badge?: string;
    badgeColor?: string;
  };
  overlay?: OverlayOptions;
  onMessage?: (payload: any) => any;
}

export interface CustomPageHandle {
  setBadge(text: string | null, color?: string): void;
  send(payload: any): void;
  onMessage(cb: (payload: any) => any): void;
  openOverlay(opts: OverlayOptions): void;
  closeOverlay(): void;
}

export interface ProxyFetchOptions {
  method?: string;
  headers?: Record<string, string>;
  body?: string | null;
}

export interface ProxyFetchResponse {
  ok: boolean;
  status: number;
  url: string;
  headers: Record<string, string>;
  text(): string;
  json<T = any>(): T;
}

export interface CreateNamespace {
  SettingMenu(opts?: SettingMenuOptions): SettingMenuHandle;
  CustomSettingsMenu(opts?: CustomPageOptions): CustomPageHandle;
  Theme(tokens: ThemeTokens): void;
  SettingsTextInput(opts?: TextInputOptions): WidgetHandle<string>;
  SettingsNumberInput(opts?: NumberInputOptions): WidgetHandle<number>;
  SettingsToggle(opts?: BaseWidgetOptions<boolean>): WidgetHandle<boolean>;
  SettingsSelect(opts: SelectOptions): WidgetHandle<string>;
  SettingsSlider(opts?: SliderOptions): WidgetHandle<number>;
  SettingsColorPicker(opts?: BaseWidgetOptions<string>): WidgetHandle<string>;
  SettingsKeyValueTable(opts?: KeyValueTableOptions): WidgetHandle<KeyValueRow[]>;
  SettingsButton(opts?: ButtonOptions): WidgetHandle<void>;
  SettingsCard(opts?: CardOptions): WidgetHandle<void>;
  SettingsRow(opts?: RowOptions): WidgetHandle<void>;
  SettingsColumn(opts?: ColumnOptions): WidgetHandle<void>;
  SettingsHeading(opts?: { id?: string; text?: string; label?: string; level?: 1 | 2 | 3 | 4 }): WidgetHandle<void>;
  SettingsText(opts?: { id?: string; text: string; variant?: string; mono?: boolean }): WidgetHandle<void>;
  SettingsMarkdown(opts?: { id?: string; content?: string; text?: string }): WidgetHandle<void>;
  SettingsBadge(opts?: { id?: string; text?: string; label?: string; variant?: string }): WidgetHandle<void>;
  SettingsDivider(opts?: { id?: string }): WidgetHandle<void>;
  SettingsProgress(opts?: { id?: string; label?: string; value?: number; max?: number }): WidgetHandle<number>;
}

export interface NocRuntime {
  log(msg: string): void;
  error(msg: string): void;
  on<T = any>(event: string, cb: (payload: T) => void): void;
  storage: {
    get(key: string): string | null;
    set(key: string, value: string): void;
  };
  settings: {
    get(key: string): string | null;
    set(key: string, value: string): void;
  };
  chat: {
    send(chatId: string, text: string): void;
  };
  sendChatMessage(chatId: string, text: string): void;
  showNotification(title: string, body: string): void;
  net: {
    fetch(url: string, opts?: ProxyFetchOptions): ProxyFetchResponse;
  };
  permissions: {
    has(perm: PermissionCode): boolean;
  };
  ui: {
    toast(msg: string): void;
    registerSettingsMenu(menu: SettingMenuHandle): void;
    registerCustomPage(opts: CustomPageOptions): CustomPageHandle;
    setSidebarBadge(text: string | null, color?: string): void;
    onCustomMessage(cb: (payload: any) => any): void;
    sendToCustomPage(payload: any): void;
    openOverlay(opts: OverlayOptions): void;
    closeOverlay(): void;
    setTheme(tokens: ThemeTokens): void;
    clearTheme(): void;
  };
}
