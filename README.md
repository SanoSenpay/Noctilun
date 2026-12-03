<div align="center">

  <img src="./assets/banner.svg" alt="Noctilun Banner" width="100%" />

  <p>
    <img src="https://img.shields.io/badge/FunPay-Desktop_Client-0EA5E9?style=for-the-badge&logo=rocket&logoColor=white" alt="FunPay Client" />
    <a href="https://github.com/SanoSenpay/Noctilun/releases">
      <img src="https://img.shields.io/github/downloads/SanoSenpay/Noctilun/total?style=for-the-badge&label=Downloads&color=38BDF8&logo=github&logoColor=white" alt="Downloads" />
    </a>
    <img src="https://img.shields.io/badge/Tauri_+_Rust-Core-0284C7?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri" />
    <a href="https://github.com/SanoSenpay/Foxen">
      <img src="https://img.shields.io/badge/By-Foxen-7DD3FC?style=for-the-badge&logo=github&logoColor=0C4A6E" alt="By Foxen" />
    </a>
  </p>

  <h3>Настольный клиент для продавцов FunPay с ИИ-ассистентом, аналитикой и плагинами</h3>

  <p>
    <a href="#-мессенджер-и-приватность">Чаты</a> •
    <a href="#-статистика-и-заказы">Аналитика</a> •
    <a href="#-ии-ассистент-и-mcp">ИИ-Агент</a> •
    <a href="#-плагины-и-безопасность">Плагины</a> •
    <a href="#-профиль-и-кастомизация">Внешний вид</a> •
    <a href="#-установка">Установка</a>
  </p>

</div>

<img src="./assets/divider.svg" width="100%" />

<!-- ==================== БЛОК 1: ЧАТЫ ==================== -->
<a id="-мессенджер-и-приватность"></a>
<table>
  <tr>
    <td width="58%" align="center">
      <img src="./assets/screenshots/Chat.png" alt="Чаты Noctilun" width="100%" />
    </td>
    <td width="42%" valign="middle">
      <h3>💬 Мессенджер и CRM</h3>
      <p>Быстрая работа с покупателями без лишних вкладок браузера.</p>
      <ul>
        <li><b>Режим приватности:</b> автоматическое размытие неактивных диалогов на экране.</li>
        <li><b>Организация:</b> закрепление, скрытие чатов, поиск по сообщениям и статусы онлайн.</li>
        <li><b>CRM-карточка:</b> цветные теги, личные заметки и история заказов прямо в чате.</li>
        <li><b>Редактор скриншотов:</b> обрезка, стрелки, текст и блюр данных перед отправкой.</li>
      </ul>
    </td>
  </tr>
</table>

<br />

<!-- ==================== БЛОК 2: СТАТИСТИКА ==================== -->
<a id="-статистика-и-заказы"></a>
<table>
  <tr>
    <td width="42%" valign="middle">
      <h3>📊 Аналитика и Заказы</h3>
      <p>Полный контроль над выручкой, лотами и отзывами в одном окне.</p>
      <ul>
        <li><b>Живые графики:</b> динамика продаж и выручки за 24 часа, 7 дней, 30 дней или всё время.</li>
        <li><b>Метрики:</b> общий доход, количество заказов, средний чек и процент успешных сделок.</li>
        <li><b>История заказов:</b> мгновенный поиск по номеру, нику или товару и фильтры по статусам.</li>
        <li><b>Лоты и отзывы:</b> редактирование предложений и быстрые ответы покупателям.</li>
      </ul>
    </td>
    <td width="58%" align="center">
      <img src="./assets/screenshots/Statistics.png" alt="Статистика и аналитика" width="100%" />
    </td>
  </tr>
</table>

<br />

<!-- ==================== БЛОК 3: ИИ-АССИСТЕНТ ==================== -->
<a id="-ии-ассистент-и-mcp"></a>
<table>
  <tr>
    <td width="58%" align="center">
      <img src="./assets/screenshots/AiAgent.png" alt="ИИ-Ассистент Noctilun" width="100%" />
    </td>
    <td width="42%" valign="middle">
      <h3>🤖 ИИ-Ассистент и Автоматизация</h3>
      <p>Локальные и облачные нейросети, которые помогают продавать быстрее.</p>
      <ul>
        <li><b>Контекст и команды:</b> упоминайте <code>@</code> для контекста и <code>/</code> для быстрых действий.</li>
        <li><b>Поддержка MCP:</b> подключение внешних инструментов, помощь со спорами и генерация плагинов.</li>
        <li><b>Автовыдача и автоответы:</b> выдача ключей из локальной базы с уведомлением об остатках.</li>
        <li><b>Контроль действий:</b> отправка сообщений через ИИ всегда требует вашего подтверждения.</li>
      </ul>
    </td>
  </tr>
</table>

<br />

<!-- ==================== БЛОК 4: ПЛАГИНЫ ==================== -->
<a id="-плагины-и-безопасность"></a>
<table>
  <tr>
    <td width="42%" valign="middle">
      <h3>🧩 Изолированные плагины</h3>
      <p>Расширяйте функционал через модули <code>.nocpl</code> без риска для аккаунта.</p>
      <ul>
        <li><b>Среда QuickJS:</b> каждый плагин работает в отдельном потоке с лимитами (64 МБ RAM, 500 мс CPU Watchdog).</li>
        <li><b>Zero-Trust прокси:</b> прямой доступ к DOM, файлам и cookie <code>golden_key</code> заблокирован на уровне хоста.</li>
        <li><b>Контроль прав:</b> прозрачный список разрешений перед установкой и свои разделы в интерфейсе.</li>
      </ul>
    </td>
    <td width="58%" align="center">
      <img src="./assets/screenshots/plugins.png" alt="Система плагинов" width="100%" />
    </td>
  </tr>
</table>

<img src="./assets/divider.svg" width="100%" />

<!-- ==================== БЛОК 5: ВИТРИНА (ПРОФИЛЬ + КАСТОМИЗАЦИЯ) ==================== -->
<a id="-профиль-и-кастомизация"></a>
<div align="center">
  <h2>🎨 Профиль и Кастомизация</h2>
  <p>Настройте интерфейс под себя — от светлой темы <b>Arctic Blue</b> до полупрозрачного <b>Glassmorphism</b>.</p>
</div>

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <img src="./assets/screenshots/Profile.png" alt="Профиль продавца" width="100%" />
      <br /><br />
      <b>Оформление профиля</b><br />
      <sub>Кастомные баннеры, визуальные эффекты никнейма, быстрый доступ к балансу, рейтингу, лотам и отзывам.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <img src="./assets/screenshots/customization.png" alt="Настройки оформления" width="100%" />
      <br /><br />
      <b>Гибкий интерфейс</b><br />
      <sub>Светлая, тёмная и стеклянная (Mica) темы, акцентные цвета, загрузка фонов, импорт <code>.fptheme</code> и языки RU/EN.</sub>
    </td>
  </tr>
</table>

<img src="./assets/divider.svg" width="100%" />

<!-- ==================== БЛОК 6: ПОД КАПОТОМ (3 КОЛОНКИ) ==================== -->
<div align="center">
  <h2>🛡️ Под капотом</h2>
</div>

<table>
  <tr>
    <td width="33%" align="center" valign="top">
      <h4>👥 Мультиаккаунтинг</h4>
      <sub>Мгновенное переключение между несколькими профилями FunPay. Вход через встроенный браузер или вручную.</sub>
    </td>
    <td width="33%" align="center" valign="top">
      <h4>🔐 Анти-бан и Шифрование</h4>
      <sub>Локальное шифрование ключей, контроль частоты запросов, имитация живой печати и защита от зацикливания.</sub>
    </td>
    <td width="33%" align="center" valign="top">
      <h4>⚡ Работа в фоне</h4>
      <sub>Сворачивание в трей, облегчённый режим при бездействии, звуковые уведомления, автозапуск и автообновления.</sub>
    </td>
  </tr>
</table>

<img src="./assets/divider.svg" width="100%" />

<!-- ==================== БЛОК 7: УСТАНОВКА ==================== -->
<a id="-установка"></a>
## 🚀 Быстрый старт

1. Скачайте актуальный установщик на странице **[Releases](../../releases)**.
2. Запустите **Noctilun** и войдите в свой аккаунт FunPay.
3. Выберите тему, настройте автоответчик или подключите локальную нейросеть в настройках.

<details>
<summary><b>🛠️ Сборка из исходников</b></summary>

```bash
git clone https://github.com/SanoSenpay/Noctilun.git
cd Noctilun
npm install
npm run tauri dev   # режим разработки
npm run tauri build # релизная сборка