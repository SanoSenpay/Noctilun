export * from './types.js';
import type {
  CreateNamespace,
  CustomPageOptions,
  NocRuntime,
  PluginManifestV2,
  SettingMenuHandle,
  SettingMenuOptions,
  WidgetHandle,
  WidgetType,
} from './types.js';

declare const globalThis: {
  noc?: NocRuntime;
  Create?: CreateNamespace;
  window?: any;
};

/** Identity helper giving authors autocomplete & static verification on manifest.json */
export function defineManifest(manifest: PluginManifestV2): PluginManifestV2 {
  return manifest;
}

/** Connect a custom HTML page running inside `noc-plugin://<id>/` to the host QuickJS backend over postMessage. */
export function connectCustomPageBridge(targetWindow?: any) {
  const win = targetWindow ?? (typeof globalThis.window !== 'undefined' ? globalThis.window : undefined);
  let reqSeq = 1;
  const pending = new Map<number, { resolve: (v: any) => void; reject: (e: any) => void }>();
  const hostListeners: Array<(payload: any) => void> = [];

  if (win && typeof win.addEventListener === 'function') {
    win.addEventListener('message', (ev: MessageEvent) => {
      const msg = ev?.data;
      if (!msg || typeof msg !== 'object') return;
      if (msg.__nocRpcReply && pending.has(msg.id)) {
        const entry = pending.get(msg.id)!;
        pending.delete(msg.id);
        if (msg.ok) entry.resolve(msg.result);
        else entry.reject(new Error(msg.error || 'RPC error'));
      } else if (msg.__nocHostMessage) {
        for (const cb of hostListeners) cb(msg.payload);
      }
    });
  }

  return {
    request<T = any>(payload: any, timeoutMs = 4000): Promise<T> {
      return new Promise((resolve, reject) => {
        if (!win?.parent || win.parent === win) {
          reject(new Error('Noctilun custom page host window not found'));
          return;
        }
        const id = reqSeq++;
        const timer = setTimeout(() => {
          if (pending.has(id)) {
            pending.delete(id);
            reject(new Error('Noctilun RPC request timed out'));
          }
        }, timeoutMs);
        pending.set(id, {
          resolve: (v) => {
            clearTimeout(timer);
            resolve(v);
          },
          reject: (e) => {
            clearTimeout(timer);
            reject(e);
          },
        });
        win.parent.postMessage({ __nocRpc: true, id, payload }, '*');
      });
    },
    emit(payload: any): void {
      if (win?.parent && win.parent !== win) {
        win.parent.postMessage({ __nocEvent: true, payload }, '*');
      }
    },
    onHostMessage(cb: (payload: any) => void): () => void {
      hostListeners.push(cb);
      return () => {
        const idx = hostListeners.indexOf(cb);
        if (idx >= 0) hostListeners.splice(idx, 1);
      };
    },
  };
}

/**
 * Browser / Node mock environment mirroring Noctilun's QuickJS `noc` and `Create` runtime
 * so plugin developers can unit-test plugins outside the desktop binary.
 */
export function createMockNoc(options?: {
  grantedPermissions?: string[];
  fetchMock?: (url: string, init?: any) => { status: number; body: string; headers?: Record<string, string> };
}) {
  const granted = new Set(options?.grantedPermissions ?? ['storage', 'ui.settings', 'notifications']);
  const kv = new Map<string, string>();
  const handlers: Record<string, Array<(payload: any) => void>> = {};
  const customHandlers: Array<(payload: any) => any> = [];
  const logs: Array<{ level: 'info' | 'error'; message: string }> = [];
  const sentMessages: Array<{ chatId: string; text: string }> = [];
  const notifications: Array<{ title: string; body: string }> = [];
  let registeredMenu: SettingMenuHandle | null = null;
  let nextId = 1;
  const registry: Record<string, any> = {};

  function requirePerm(perm: string) {
    if (!granted.has(perm)) {
      throw new Error(`PermissionDenied: ${perm}`);
    }
  }

  function makeWidget<T = any>(type: WidgetType, opts: any = {}): WidgetHandle<T> {
    const id = opts.id ? String(opts.id) : `ctl_${nextId++}`;
    const defVal = opts.defaultValue !== undefined ? opts.defaultValue : opts.default;
    const state: any = {
      ...opts,
      type,
      id,
      default: defVal,
      value: opts.value !== undefined ? opts.value : defVal,
      error: opts.error ?? null,
      disabled: Boolean(opts.disabled),
      visible: opts.visible !== undefined ? Boolean(opts.visible) : true,
    };
    const children: WidgetHandle[] = Array.isArray(opts.children) ? [...opts.children] : [];
    const tabsList: any[] = Array.isArray(opts.tabs) ? [...opts.tabs] : [];

    const widget: WidgetHandle<T> = {
      id,
      type,
      add(item) {
        if (Array.isArray(item)) children.push(...item);
        else if (item) children.push(item);
        return widget;
      },
      getValue: () => state.value,
      setValue(v) {
        state.value = v;
        return widget;
      },
      setError(msg) {
        state.error = msg ? String(msg) : null;
        return widget;
      },
      setDisabled(flag) {
        state.disabled = Boolean(flag);
        return widget;
      },
      setVisible(flag) {
        state.visible = Boolean(flag);
        return widget;
      },
      setLabel(t) {
        state.label = String(t);
        return widget;
      },
      setDescription(t) {
        state.description = String(t);
        return widget;
      },
      setText(t) {
        state.text = String(t);
        return widget;
      },
      setOptions(o) {
        state.options = [...o];
        return widget;
      },
      setProgress(v) {
        state.value = Number(v);
        return widget;
      },
      toJSON() {
        return {
          ...state,
          children: children.map((c) => c.toJSON()),
          ...(type === 'tabs'
            ? {
                tabs: tabsList.map((t) => ({
                  ...t,
                  children: (t._children || []).map((c: WidgetHandle) => c.toJSON()),
                })),
              }
            : {}),
        };
      },
    };
    registry[id] = { widget, state, callbacks: opts };
    return widget;
  }

  const Create: CreateNamespace = {
    SettingMenu(opts: SettingMenuOptions = {}) {
      const root = makeWidget(opts.tabs === false ? 'column' : 'tabs', { id: '__root__' });
      const tabsArr: any[] = [];
      const menu: SettingMenuHandle = {
        title: opts.title ?? 'Настройки плагина',
        description: opts.description ?? '',
        width: opts.width ?? 740,
        addTab(tabOpts) {
          const tab: any = {
            id: tabOpts.id ?? `tab_${nextId++}`,
            label: tabOpts.label,
            icon: tabOpts.icon,
            _children: [] as WidgetHandle[],
            add(item: WidgetHandle | WidgetHandle[]) {
              if (Array.isArray(item)) tab._children.push(...item);
              else if (item) tab._children.push(item);
              return tab;
            },
          };
          tabsArr.push(tab);
          return tab;
        },
        add(item) {
          root.add(item);
          return menu;
        },
        getValues() {
          const out: Record<string, any> = {};
          for (const [k, entry] of Object.entries(registry)) {
            if (entry.state.value !== undefined) out[k] = entry.state.value;
          }
          return out;
        },
        setValues(vals) {
          for (const [k, v] of Object.entries(vals)) {
            if (registry[k]) registry[k].widget.setValue(v);
          }
          return menu;
        },
        toSchema() {
          return {
            mode: 'live',
            title: menu.title,
            description: menu.description,
            width: menu.width,
            root:
              opts.tabs === false
                ? root.toJSON()
                : {
                    type: 'tabs',
                    id: '__root_tabs__',
                    tabs: tabsArr.map((t) => ({
                      id: t.id,
                      label: t.label,
                      icon: t.icon,
                      children: t._children.map((c: WidgetHandle) => c.toJSON()),
                    })),
                  },
          };
        },
        commit: () => JSON.stringify(menu.toSchema()),
      };
      return menu;
    },
    CustomSettingsMenu: (opts: CustomPageOptions = {}) => noc.ui.registerCustomPage(opts),
    Theme: (tokens) => noc.ui.setTheme(tokens),
    SettingsTextInput: (o: any = {}) => makeWidget(o.multiline ? 'textarea' : 'input', o),
    SettingsNumberInput: (o: any = {}) => makeWidget('input', { ...o, inputType: 'number' }),
    SettingsToggle: (o: any = {}) => makeWidget('toggle', o),
    SettingsSelect: (o: any) => makeWidget('select', o),
    SettingsSlider: (o: any = {}) => makeWidget('slider', o),
    SettingsColorPicker: (o: any = {}) => makeWidget('color_picker', o),
    SettingsKeyValueTable: (o: any = {}) => makeWidget('key_value_table', o),
    SettingsButton: (o: any = {}) => makeWidget('button', o),
    SettingsCard: (o: any = {}) => makeWidget('card', o),
    SettingsRow: (o: any = {}) => makeWidget('row', o),
    SettingsColumn: (o: any = {}) => makeWidget('column', o),
    SettingsHeading: (o: any = {}) => makeWidget('heading', o),
    SettingsText: (o: any = {}) => makeWidget('text', o),
    SettingsMarkdown: (o: any = {}) => makeWidget('markdown', o),
    SettingsBadge: (o: any = {}) => makeWidget('badge', o),
    SettingsDivider: (o: any = {}) => makeWidget('divider', o),
    SettingsProgress: (o: any = {}) => makeWidget('progress', o),
  };

  let sidebarBadge: string | null = null;
  let activeTheme: Record<string, string> | null = null;
  let activeOverlay: any = null;

  const noc: NocRuntime = {
    log: (message) => logs.push({ level: 'info', message }),
    error: (message) => logs.push({ level: 'error', message }),
    on(event, cb) {
      handlers[event] ??= [];
      handlers[event].push(cb);
    },
    storage: {
      get: (key) => {
        requirePerm('storage');
        return kv.get(key) ?? null;
      },
      set: (key, val) => {
        requirePerm('storage');
        kv.set(key, val);
      },
    },
    settings: {
      get: (key) => kv.get(`settings:${key}`) ?? null,
      set: (key, val) => kv.set(`settings:${key}`, val),
    },
    chat: {
      send: (chatId, text) => {
        requirePerm('chat.send');
        sentMessages.push({ chatId, text });
      },
    },
    sendChatMessage: (chatId, text) => noc.chat.send(chatId, text),
    showNotification: (title, body) => {
      requirePerm('notifications');
      notifications.push({ title, body });
    },
    net: {
      fetch(url, init) {
        if (!url.startsWith('https://')) {
          throw new Error('SSRFGuard: only https:// URLs are permitted');
        }
        if (!options?.fetchMock) {
          throw new Error(`Mock fetch not configured for ${url}`);
        }
        const res = options.fetchMock(url, init);
        return {
          ok: res.status >= 200 && res.status < 300,
          status: res.status,
          url,
          headers: res.headers ?? {},
          text: () => res.body,
          json: () => JSON.parse(res.body),
        };
      },
    },
    permissions: {
      has: (p) => granted.has(p),
    },
    ui: {
      toast: (msg) => notifications.push({ title: 'Noctilun', body: msg }),
      registerSettingsMenu: (menu) => {
        registeredMenu = menu;
      },
      registerCustomPage: (opts) => {
        if (opts.page) requirePerm('ui.custom_page');
        if (opts.onMessage) customHandlers.push(opts.onMessage);
        return {
          setBadge: (t) => noc.ui.setSidebarBadge(t),
          send: (p) => noc.ui.sendToCustomPage(p),
          onMessage: (cb) => noc.ui.onCustomMessage(cb),
          openOverlay: (o) => noc.ui.openOverlay(o),
          closeOverlay: () => noc.ui.closeOverlay(),
        };
      },
      setSidebarBadge: (text) => {
        sidebarBadge = text;
      },
      onCustomMessage: (cb) => {
        customHandlers.push(cb);
      },
      sendToCustomPage: () => {},
      openOverlay: (opts) => {
        requirePerm('ui.overlay');
        activeOverlay = opts;
      },
      closeOverlay: () => {
        activeOverlay = null;
      },
      setTheme: (tokens) => {
        requirePerm('ui.theme');
        activeTheme = { ...(tokens as Record<string, string>) };
      },
      clearTheme: () => {
        activeTheme = null;
      },
    },
  };

  return {
    noc,
    Create,
    emit(event: string, payload: any) {
      for (const h of handlers[event] ?? []) h(payload);
    },
    async invokeCustomMessage(payload: any) {
      for (const h of customHandlers) {
        const res = await h(payload);
        if (res !== undefined) return res;
      }
      return null;
    },
    inspectState: () => ({
      logs,
      sentMessages,
      notifications,
      registeredMenu,
      sidebarBadge,
      activeTheme,
      activeOverlay,
    }),
  };
}

/** Active QuickJS globals when executed inside Noctilun desktop host, or lazy mock fallback */
export function getNoctilunEnv(): { noc: NocRuntime; Create: CreateNamespace } {
  if (globalThis.noc && globalThis.Create) {
    return { noc: globalThis.noc, Create: globalThis.Create };
  }
  const mock = createMockNoc();
  return { noc: mock.noc, Create: mock.Create };
}
