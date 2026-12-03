// Noctilun Auto-Reply & Digital Key Dispenser Plugin
// Conforming to @noctilun/sdk specifications

var api = typeof noc !== "undefined" ? noc : foxen;
api.log("Плагин автоответа и автовыдачи Noctilun инициализирован");

// Default configuration
var config = {
  enabled: true,
  instantDelivery: true,
  typingDelay: 1.5,
  nightModeAction: "always_on",
  greetingText: "Здравствуйте! Товар в наличии и передается моментально. Ожидаю подтверждения оплаты.",
  deliveryKeywords: "ключ, код, товар, где товар, оплатил",
  deliveryTemplate: "Здравствуйте! Ваш цифровой ключ: {KEY}. Активируйте в клиенте Steam. Спасибо за покупку, пожалуйста подтвердите получение заказа!",
  keyPool: "STEAM-99A1-NOCT-001\nSTEAM-99A2-NOCT-002\nSTEAM-99A3-NOCT-003",
  notifyLowStock: true
};

// Load saved settings if available
function loadSettings() {
  try {
    var raw = api.settings ? api.settings.get("config") : null;
    if (raw) {
      var parsed = typeof raw === "string" ? JSON.parse(raw) : raw;
      for (var k in parsed) {
        if (parsed.hasOwnProperty(k)) {
          config[k] = parsed[k];
        }
      }
      api.log("Настройки плагина обновлены из хранилища");
    }
  } catch (e) {
    api.log("Ошибка загрузки настроек: " + e);
  }
}
loadSettings();

// Listen for dynamic settings update from Noctilun UI modal
api.on("settings.changed", function(newSettings) {
  try {
    var parsed = typeof newSettings === "string" ? JSON.parse(newSettings) : newSettings;
    for (var k in parsed) {
      if (parsed.hasOwnProperty(k)) {
        config[k] = parsed[k];
      }
    }
    api.log("Получены обновленные настройки через событие settings.changed");
  } catch (e) {
    api.log("Ошибка парсинга settings.changed: " + e);
  }
});

// Incoming message handler
api.on("chat.message", function(msg) {
  if (!config.enabled) return;
  if (msg.is_outgoing) return;

  var text = (msg.text || "").toLowerCase();
  var keywords = (config.deliveryKeywords || "")
    .split(",")
    .map(function(s) { return s.trim().toLowerCase(); })
    .filter(function(s) { return s.length > 0; });

  var isDeliveryTrigger = keywords.some(function(kw) {
    return text.indexOf(kw) !== -1;
  });

  if (isDeliveryTrigger && config.instantDelivery) {
    var keys = (config.keyPool || "")
      .split("\n")
      .map(function(s) { return s.trim(); })
      .filter(function(s) { return s.length > 0; });

    if (keys.length > 0) {
      var dispatchedKey = keys.shift();
      config.keyPool = keys.join("\n");
      if (api.settings) {
        api.settings.set("config", JSON.stringify(config));
      }

      var reply = (config.deliveryTemplate || "")
        .replace("{KEY}", dispatchedKey)
        .replace("{USER}", msg.sender || "Покупатель")
        .replace("{ORDER_ID}", msg.chat_id || "");

      api.sendChatMessage(msg.chat_id, reply);
      api.showNotification("Noctilun: Автовыдача", "Выдан цифровой ключ покупателю " + (msg.sender || ""));
      api.log("Ключ " + dispatchedKey + " успешно выдан в чат " + msg.chat_id + ". Остаток ключей: " + keys.length);

      if (keys.length < 3 && config.notifyLowStock) {
        api.showNotification("Noctilun: Внимание", "В пуле плагина автовыдачи осталось менее 3 ключей!");
      }
    } else {
      var emptyNotice = "Здравствуйте! Ваш заказ принят. Ожидается пополнение партии ключей продавцом (в течение нескольких минут).";
      api.sendChatMessage(msg.chat_id, emptyNotice);
      api.showNotification("Noctilun: Ключи закончились", "Покупатель запросил ключ, но пул пуст!");
    }
  } else if (text.indexOf("привет") !== -1 || text.indexOf("здравствуйте") !== -1 || text.indexOf("ку") !== -1) {
    var greeting = config.greetingText || "Здравствуйте! Товар в наличии.";
    api.sendChatMessage(msg.chat_id, greeting);
    api.log("Отправлен автоответ приветствия покупателю " + msg.sender);
  }
});
