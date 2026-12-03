// Noctilun QuickJS Built-in Runtime & Create.* Reactive UI SDK
(function () {
  noc._handlers = {};
  noc.on = function (event, callback) {
    if (!noc._handlers[event]) {
      noc._handlers[event] = [];
    }
    noc._handlers[event].push(callback);
  };

  noc._emit = function (event, data) {
    var handlers = noc._handlers[event];
    if (handlers) {
      for (var i = 0; i < handlers.length; i++) {
        try {
          handlers[i](data);
        } catch (e) {
          noc.error("Event error: " + e);
        }
      }
    }
  };

  noc.net.fetch = function (url, opts) {
    var payload = {
      url: url,
      method: opts && opts.method ? opts.method : "GET",
      headers: opts && opts.headers ? opts.headers : {},
      body: opts && opts.body !== undefined && opts.body !== null ? String(opts.body) : null,
    };
    var raw = noc.net._fetchRaw(JSON.stringify(payload));
    var parsed = JSON.parse(raw);
    return {
      ok: parsed.status >= 200 && parsed.status < 300,
      status: parsed.status,
      url: parsed.url,
      headers: parsed.headers,
      text: function () {
        return parsed.body;
      },
      json: function () {
        return JSON.parse(parsed.body);
      },
    };
  };

  // ---------------- Reactive UI Engine (Create.SettingMenu) ----------------
  noc.ui._registry = {};
  noc.ui._nextId = 1;
  noc.ui._settingsMenu = null;

  function cloneValue(val) {
    if (val === undefined || val === null) return val;
    if (typeof val === "object") {
      try {
        return JSON.parse(JSON.stringify(val));
      } catch (_) {
        return val;
      }
    }
    return val;
  }

  function createWidget(type, opts) {
    var cfg = opts || {};
    var id = cfg.id ? String(cfg.id) : "ctl_" + noc.ui._nextId++;
    var defaultVal = cfg.defaultValue !== undefined ? cfg.defaultValue : cfg.default;
    var initialVal = cfg.value !== undefined ? cfg.value : defaultVal;

    var state = {
      type: type,
      id: id,
      label: cfg.label !== undefined ? cfg.label : undefined,
      title: cfg.title !== undefined ? cfg.title : undefined,
      subtitle: cfg.subtitle !== undefined ? cfg.subtitle : undefined,
      description: cfg.description !== undefined ? cfg.description : undefined,
      placeholder: cfg.placeholder !== undefined ? cfg.placeholder : undefined,
      text: cfg.text !== undefined ? cfg.text : undefined,
      content: cfg.content !== undefined ? cfg.content : undefined,
      level: cfg.level !== undefined ? cfg.level : undefined,
      variant: cfg.variant !== undefined ? cfg.variant : undefined,
      mono: cfg.mono !== undefined ? Boolean(cfg.mono) : undefined,
      icon: cfg.icon !== undefined ? cfg.icon : undefined,
      inputType: cfg.inputType !== undefined ? cfg.inputType : undefined,
      rows: cfg.rows !== undefined ? cfg.rows : undefined,
      maxLength: cfg.maxLength !== undefined ? cfg.maxLength : undefined,
      min: cfg.min !== undefined ? cfg.min : undefined,
      max: cfg.max !== undefined ? cfg.max : undefined,
      step: cfg.step !== undefined ? cfg.step : undefined,
      unit: cfg.unit !== undefined ? cfg.unit : undefined,
      gap: cfg.gap !== undefined ? cfg.gap : undefined,
      align: cfg.align !== undefined ? cfg.align : undefined,
      justify: cfg.justify !== undefined ? cfg.justify : undefined,
      wrap: cfg.wrap !== undefined ? Boolean(cfg.wrap) : undefined,
      keyPlaceholder: cfg.keyPlaceholder !== undefined ? cfg.keyPlaceholder : undefined,
      valuePlaceholder: cfg.valuePlaceholder !== undefined ? cfg.valuePlaceholder : undefined,
      options: cfg.options ? cloneValue(cfg.options) : undefined,
      default: cloneValue(defaultVal),
      value: cloneValue(initialVal),
      error: cfg.error || null,
      disabled: Boolean(cfg.disabled),
      visible: cfg.visible !== undefined ? Boolean(cfg.visible) : true,
    };

    var children = Array.isArray(cfg.children) ? cfg.children.slice() : [];
    var tabsList = Array.isArray(cfg.tabs) ? cfg.tabs.slice() : [];

    var node = {
      id: id,
      type: type,
      _state: state,
      _callbacks: {
        onInput: typeof cfg.onInput === "function" ? cfg.onInput : null,
        onChange: typeof cfg.onChange === "function" ? cfg.onChange : null,
        onSubmit: typeof cfg.onSubmit === "function" ? cfg.onSubmit : null,
        onClick: typeof cfg.onClick === "function" ? cfg.onClick : null,
        validate: typeof cfg.validate === "function" ? cfg.validate : null,
      },
      _children: children,
      _tabs: tabsList,
      add: function (itemOrList) {
        if (Array.isArray(itemOrList)) {
          for (var i = 0; i < itemOrList.length; i++) {
            children.push(itemOrList[i]);
          }
        } else if (itemOrList) {
          children.push(itemOrList);
        }
        return node;
      },
      getValue: function () {
        return cloneValue(state.value);
      },
      setValue: function (v) {
        state.value = cloneValue(v);
        return node;
      },
      setError: function (msg) {
        state.error = msg ? String(msg) : null;
        return node;
      },
      setDisabled: function (flag) {
        state.disabled = Boolean(flag);
        return node;
      },
      setVisible: function (flag) {
        state.visible = Boolean(flag);
        return node;
      },
      setLabel: function (t) {
        state.label = t !== undefined && t !== null ? String(t) : "";
        return node;
      },
      setDescription: function (t) {
        state.description = t !== undefined && t !== null ? String(t) : "";
        return node;
      },
      setText: function (t) {
        state.text = t !== undefined && t !== null ? String(t) : "";
        if (type === "markdown") state.content = state.text;
        return node;
      },
      setOptions: function (optsArr) {
        state.options = cloneValue(optsArr || []);
        return node;
      },
      setProgress: function (v) {
        state.value = Number(v);
        return node;
      },
      toJSON: function () {
        var out = {};
        for (var k in state) {
          if (state.hasOwnProperty(k) && state[k] !== undefined) {
            out[k] = state[k];
          }
        }
        if (children.length > 0 || type === "card" || type === "row" || type === "column" || type === "accordion") {
          out.children = children.map(function (c) {
            return c && typeof c.toJSON === "function" ? c.toJSON() : c;
          });
        }
        if (type === "tabs") {
          out.tabs = tabsList.map(function (t) {
            return {
              id: t.id,
              label: t.label,
              icon: t.icon,
              children: (t._children || t.children || []).map(function (c) {
                return c && typeof c.toJSON === "function" ? c.toJSON() : c;
              }),
            };
          });
        }
        return out;
      },
    };

    noc.ui._registry[id] = node;
    return node;
  }

  var Create = {
    SettingMenu: function (opts) {
      var cfg = opts || {};
      var useTabs = cfg.tabs !== undefined ? Boolean(cfg.tabs) : true;
      var root = useTabs
        ? createWidget("tabs", { id: "__root_tabs__", tabs: [] })
        : createWidget("column", { id: "__root_col__", gap: 14, children: [] });

      var menu = {
        title: cfg.title || "Настройки плагина",
        description: cfg.description || "",
        width: cfg.width || 740,
        _onSave: typeof cfg.onSave === "function" ? cfg.onSave : null,
        _onReset: typeof cfg.onReset === "function" ? cfg.onReset : null,
        addTab: function (tabOpts) {
          var tCfg = tabOpts || {};
          var tabObj = {
            id: String(tCfg.id || "tab_" + noc.ui._nextId++),
            label: String(tCfg.label || "Вкладка"),
            icon: tCfg.icon || undefined,
            _children: [],
            add: function (itemOrList) {
              if (Array.isArray(itemOrList)) {
                for (var i = 0; i < itemOrList.length; i++) {
                  tabObj._children.push(itemOrList[i]);
                }
              } else if (itemOrList) {
                tabObj._children.push(itemOrList);
              }
              return tabObj;
            },
          };
          if (root.type !== "tabs") {
            root = createWidget("tabs", { id: "__root_tabs__", tabs: [] });
          }
          root._tabs.push(tabObj);
          return tabObj;
        },
        add: function (itemOrList) {
          root.add(itemOrList);
          return menu;
        },
        getValues: function () {
          var values = {};
          for (var id in noc.ui._registry) {
            if (!noc.ui._registry.hasOwnProperty(id)) continue;
            var n = noc.ui._registry[id];
            if (n._state.value !== undefined) {
              values[id] = cloneValue(n._state.value);
            }
          }
          return values;
        },
        setValues: function (vals) {
          if (!vals || typeof vals !== "object") return menu;
          for (var k in vals) {
            if (vals.hasOwnProperty(k) && noc.ui._registry[k]) {
              noc.ui._registry[k].setValue(vals[k]);
            }
          }
          return menu;
        },
        toSchema: function () {
          return {
            mode: "live",
            title: menu.title,
            description: menu.description,
            width: menu.width,
            root: root.toJSON(),
          };
        },
        commit: function () {
          var json = JSON.stringify(menu.toSchema());
          if (typeof noc.ui._commitSettingsSchema === "function") {
            noc.ui._commitSettingsSchema(json);
          }
          return json;
        },
      };

      return menu;
    },

    SettingsTextInput: function (opts) {
      var cfg = opts || {};
      var type = cfg.multiline ? "textarea" : "input";
      var nextOpts = {};
      for (var k in cfg) {
        if (cfg.hasOwnProperty(k)) nextOpts[k] = cfg[k];
      }
      if (cfg.password && !cfg.multiline) {
        nextOpts.inputType = "password";
      }
      return createWidget(type, nextOpts);
    },
    SettingsNumberInput: function (opts) {
      var cfg = opts || {};
      var nextOpts = {};
      for (var k in cfg) {
        if (cfg.hasOwnProperty(k)) nextOpts[k] = cfg[k];
      }
      nextOpts.inputType = "number";
      return createWidget("input", nextOpts);
    },
    SettingsToggle: function (opts) {
      return createWidget("toggle", opts);
    },
    SettingsSelect: function (opts) {
      return createWidget("select", opts);
    },
    SettingsSlider: function (opts) {
      return createWidget("slider", opts);
    },
    SettingsColorPicker: function (opts) {
      return createWidget("color_picker", opts);
    },
    SettingsKeyValueTable: function (opts) {
      return createWidget("key_value_table", opts);
    },
    SettingsButton: function (opts) {
      return createWidget("button", opts);
    },
    SettingsCard: function (opts) {
      return createWidget("card", opts);
    },
    SettingsRow: function (opts) {
      return createWidget("row", opts);
    },
    SettingsColumn: function (opts) {
      return createWidget("column", opts);
    },
    SettingsTabs: function (opts) {
      return createWidget("tabs", opts);
    },
    SettingsHeading: function (opts) {
      return createWidget("heading", opts);
    },
    SettingsText: function (opts) {
      return createWidget("text", opts);
    },
    SettingsMarkdown: function (opts) {
      return createWidget("markdown", opts);
    },
    SettingsBadge: function (opts) {
      return createWidget("badge", opts);
    },
    SettingsDivider: function (opts) {
      return createWidget("divider", opts);
    },
    SettingsProgress: function (opts) {
      return createWidget("progress", opts);
    },
  };

  noc.ui.registerSettingsMenu = function (menu) {
    noc.ui._settingsMenu = menu;
    if (menu && typeof menu.commit === "function") {
      menu.commit();
    }
  };

  noc.ui._handleUiEvent = function (ev) {
    var menu = noc.ui._settingsMenu;
    if (!menu || !ev) return null;

    var type = ev.type;
    if (type === "hydrate") {
      if (ev.values) {
        menu.setValues(ev.values);
      }
      return menu.commit();
    }

    if (type === "reset") {
      for (var id in noc.ui._registry) {
        if (!noc.ui._registry.hasOwnProperty(id)) continue;
        var n = noc.ui._registry[id];
        if (n._state.default !== undefined) {
          n._state.value = cloneValue(n._state.default);
        }
        n._state.error = null;
      }
      if (menu._onReset) {
        try {
          menu._onReset(menu);
        } catch (e) {
          noc.error("Menu reset error: " + e);
        }
      }
      return menu.commit();
    }

    if (type === "save") {
      var hasErrors = false;
      for (var sid in noc.ui._registry) {
        if (!noc.ui._registry.hasOwnProperty(sid)) continue;
        var sn = noc.ui._registry[sid];
        if (sn._callbacks.validate) {
          try {
            var errMsg = sn._callbacks.validate(sn._state.value);
            sn._state.error = errMsg ? String(errMsg) : null;
            if (sn._state.error) hasErrors = true;
          } catch (ve) {
            sn._state.error = String(ve);
            hasErrors = true;
          }
        }
      }
      if (!hasErrors && menu._onSave) {
        try {
          menu._onSave(menu.getValues(), menu);
        } catch (se) {
          noc.error("Menu save error: " + se);
        }
      }
      return menu.commit();
    }

    var node = ev.componentId ? noc.ui._registry[ev.componentId] : null;
    if (!node) return menu.commit();

    if (ev.value !== undefined && type !== "click") {
      node._state.value = cloneValue(ev.value);
    }

    if (node._callbacks.validate && (type === "input" || type === "change" || type === "submit")) {
      try {
        var vErr = node._callbacks.validate(node._state.value);
        node._state.error = vErr ? String(vErr) : null;
      } catch (e) {
        node._state.error = String(e);
      }
    }

    try {
      if (type === "input" && node._callbacks.onInput) {
        node._callbacks.onInput(node._state.value, node, menu);
      } else if (type === "change" && node._callbacks.onChange) {
        node._callbacks.onChange(node._state.value, node, menu);
      } else if (type === "submit" && node._callbacks.onSubmit) {
        node._callbacks.onSubmit(node._state.value, node, menu);
      } else if (type === "click" && node._callbacks.onClick) {
        node._callbacks.onClick(node, menu);
      }
    } catch (cbErr) {
      noc.error("UI callback error (" + node.id + "): " + cbErr);
    }

    return menu.commit();
  };

  noc._emitRaw = function (eventName, payloadJson) {
    var data = null;
    if (payloadJson && payloadJson.length > 0) {
      data = JSON.parse(payloadJson);
    }
    noc._emit(eventName, data);
  };

  noc.ui._handleUiEventRaw = function (evJson) {
    if (!evJson) return null;
    var ev = JSON.parse(evJson);
    return noc.ui._handleUiEvent(ev);
  };

  noc.ui._customMessageHandlers = [];
  noc.ui.onCustomMessage = function (cb) {
    if (typeof cb === "function") {
      noc.ui._customMessageHandlers.push(cb);
    }
  };

  noc.ui._dispatchCustomMessageRaw = function (payloadJson) {
    var msg = payloadJson && payloadJson.length > 0 ? JSON.parse(payloadJson) : null;
    var results = [];
    for (var i = 0; i < noc.ui._customMessageHandlers.length; i++) {
      try {
        var r = noc.ui._customMessageHandlers[i](msg);
        if (r !== undefined) results.push(r);
      } catch (e) {
        noc.error("CustomMessage error: " + e);
      }
    }
    return results.length > 0 ? JSON.stringify(results[0]) : null;
  };

  noc.ui.sendToCustomPage = function (payload) {
    if (typeof noc.ui._sendCustomMessage === "function") {
      noc.ui._sendCustomMessage(JSON.stringify(payload === undefined ? null : payload));
    }
  };

  noc.ui.setSidebarBadge = function (text, color) {
    if (typeof noc.ui._setSidebarBadge === "function") {
      noc.ui._setSidebarBadge(
        text !== undefined && text !== null ? String(text) : "",
        color ? String(color) : ""
      );
    }
  };

  noc.ui.openOverlay = function (opts) {
    var cfg = opts || {};
    if (typeof noc.ui._setOverlay === "function") {
      noc.ui._setOverlay(JSON.stringify({
        visible: true,
        title: cfg.title || "Оверлей плагина",
        page: cfg.page || null,
        html: cfg.html || null,
        width: cfg.width || 380,
        height: cfg.height || 240,
      }));
    }
  };

  noc.ui.closeOverlay = function () {
    if (typeof noc.ui._setOverlay === "function") {
      noc.ui._setOverlay("");
    }
  };

  noc.ui.setTheme = function (tokens) {
    if (typeof noc.ui._setTheme === "function") {
      noc.ui._setTheme(JSON.stringify(tokens || {}));
    }
  };

  noc.ui.clearTheme = function () {
    if (typeof noc.ui._setTheme === "function") {
      noc.ui._setTheme("");
    }
  };

  noc.ui.registerCustomPage = function (opts) {
    var cfg = opts || {};
    if (typeof cfg.onMessage === "function") {
      noc.ui.onCustomMessage(cfg.onMessage);
    }
    if (typeof noc.ui._registerCustomPage === "function") {
      noc.ui._registerCustomPage(JSON.stringify({
        title: cfg.title || null,
        subtitle: cfg.subtitle || null,
        page: cfg.page || null,
        sidebar: cfg.sidebar || null,
        overlay: cfg.overlay || null,
      }));
    }
    return {
      setBadge: function (text, color) {
        noc.ui.setSidebarBadge(text, color);
      },
      send: function (payload) {
        noc.ui.sendToCustomPage(payload);
      },
      onMessage: function (cb) {
        noc.ui.onCustomMessage(cb);
      },
      openOverlay: function (overlayOpts) {
        noc.ui.openOverlay(overlayOpts);
      },
      closeOverlay: function () {
        noc.ui.closeOverlay();
      },
    };
  };

  Create.CustomSettingsMenu = function (opts) {
    return noc.ui.registerCustomPage(opts);
  };

  Create.Theme = function (tokens) {
    noc.ui.setTheme(tokens);
  };

  globalThis.Create = Create;
  if (typeof foxen !== "undefined") {
    foxen._handlers = noc._handlers;
    foxen.on = noc.on;
    foxen._emit = noc._emit;
    foxen._emitRaw = noc._emitRaw;
    foxen.Create = Create;
  }
})();
