<script lang="ts">
  import { Zap, X, CheckCircle2 } from '@lucide/svelte';

  export const PRESETS_100: string[] = [
    'Анализ намерений пользователя...',
    'Чтение контекста диалога...',
    'Сверка активных лотов FunPay...',
    'Опрос локального контекстного окна...',
    'Построение графа рассуждений...',
    'Инициализация песочницы QuickJS...',
    'Проверка прав и ограничений плагина...',
    'Валидация синтаксического дерева AST...',
    'Сверка статуса подтверждения заказа...',
    'Анализ истории переписки с покупателем...',
    'Проверка цифровой подписи ключа...',
    'Поиск совпадений в базе автоответов...',
    'Формирование безопасного шаблона ответа...',
    'Оценка рисков и проверка на антифрод...',
    'Синхронизация данных...',
    'Подготовка системных инструментов...',
    'Проверка параметров метода funpay_api...',
    'Вызов функции получения информации о заказе...',
    'Анализ суммы и валюты транзакции...',
    'Проверка времени удержания средств...',
    'Генерация кода функции автовыдачи...',
    'Оптимизация инструкций модели...',
    'Вычисление семантической близости запроса...',
    'Сверка формата ключей активации...',
    'Проверка остатка товара на складе...',
    'Безопасная обработка данных...',
    'Проверка времени ответа автоответчика...',
    'Форматирование разметки Markdown...',
    'Анализ тональности и вежливости ответа...',
    'Проверка стоп-слов и запрещенных тем...',
    'Защита от попыток социальной инженерии...',
    'Сверка баланса и открытых споров...',
    'Анализ отзывов и рейтинга контрагента...',
    'Проверка безопасности...',
    'Синтез рекомендаций по лоту...',
    'Подготовка данных для вывода в чат...',
    'Очистка буфера временных переменных...',
    'Дедупликация системных оповещений...',
    'Анализ таймингов активности продавца...',
    'Проверка наличия вложенных скриншотов...',
    'Сверка идентификаторов сессий...',
    'Проверка доступности локального сервера ИИ...',
    'Семплирование токенов с заданной температурой...',
    'Сжатие длинного контекста переписки...',
    'Проверка соответствия правилам площадки...',
    'Генерация хуков жизненного цикла заказа...',
    'Сверка категории игровых ценностей...',
    'Формирование инструкции для покупателя...',
    'Проверка валидности cookies сессии...',
    'Анализ частоты запросов к API...',
    'Ограничение потребления памяти QuickJS до 16 МБ...',
    'Проверка прав файловой системы fs_workspace...',
    'Построение логической цепочки доказательств...',
    'Сверка параметров гарантии заказа...',
    'Поиск шаблонов в локальных пресетах...',
    'Валидация JSON-схемы входящих аргументов...',
    'Формирование структурированного отчета...',
    'Сверка времени отправки с часовым поясом покупателя...',
    'Проверка статуса онлайн в FunPay Runner...',
    'Анализ метаданных лота...',
    'Генерация блока предварительных рассуждений...',
    'Сверка соответствия описания реальному товару...',
    'Проверка очереди фоновых задач...',
    'Оценка времени генерации токенов...',
    'Подавление галлюцинаций модели...',
    'Анализ системных сообщений саппорта...',
    'Проверка статуса арбитража сделки...',
    'Оптимизация размера полезной нагрузки...',
    'Сверка маски ключа лицензии...',
    'Проверка прав доступа к хранилищу секретов...',
    'Анализ повторных вопросов в тикете...',
    'Синхронизация счетчиков непрочитанных чатов...',
    'Подготовка блока с кодом решения...',
    'Сверка контрольных сумм плагинов...',
    'Проверка статуса эмуляции активности...',
    'Анализ контекста предыдущих сделок...',
    'Формирование ссылок на детали заказа...',
    'Сверка с локальным черным списком покупателей...',
    'Проверка лимита количества символов...',
    'Оценка качества сгенерированного ответа...',
    'Валидация регулярных выражений парсера...',
    'Сверка кодов ошибок HTTP...',
    'Проверка состояния трея и фонового демона...',
    'Анализ структуры вложенного кода...',
    'Формирование подсказок по лоту...',
    'Сверка прав администратора песочницы...',
    'Проверка формата телефонных номеров и email...',
    'Анализ наличия ссылок на сторонние ресурсы...',
    'Проверка безопасности сценария...',
    'Сверка текущей версии плагина...',
    'Формирование финальных инструкций...',
    'Анализ скорости генерации токенов...',
    'Проверка целостности транзакции...',
    'Сверка хеш-суммы конфигурации...',
    'Проверка статуса подключения...',
    'Финализация логического вывода...',
    'Очистка промежуточных токенов...',
    'Форматирование итогового ответа...',
    'Финальная проверка безопасности...',
    'Завершение синтеза ответа...',
  ];

  export interface StepItem {
    id: number;
    label: string;
    icon?: any;
  }

  let {
    status = $bindable<'idle' | 'running' | 'done'>('idle'),
    onRun,
    onCancel,
    onReset,
    presets = PRESETS_100,
  }: {
    status?: 'idle' | 'running' | 'done';
    onRun?: () => void;
    onCancel?: () => void;
    onReset?: () => void;
    presets?: string[];
  } = $props();

  let currentStepIndex = $state(0);
  let stepTimer: number | null = null;

  function handleStart() {
    status = 'running';
    currentStepIndex = 0;
    if (onRun) onRun();
    cyclePresets();
  }

  function handleCancel(e: MouseEvent) {
    e.stopPropagation();
    if (stepTimer !== null) clearTimeout(stepTimer);
    status = 'idle';
    currentStepIndex = 0;
    if (onCancel) onCancel();
  }

  function cyclePresets() {
    if (status !== 'running') return;
    if (stepTimer !== null) clearTimeout(stepTimer);

    stepTimer = window.setTimeout(() => {
      if (status === 'running') {
        currentStepIndex = (currentStepIndex + 1) % presets.length;
        cyclePresets();
      }
    }, 1500);
  }

  $effect(() => {
    if (status === 'running') {
      cyclePresets();
    } else {
      if (stepTimer !== null) {
        clearTimeout(stepTimer);
        stepTimer = null;
      }
    }

    return () => {
      if (stepTimer !== null) clearTimeout(stepTimer);
    };
  });
</script>

<div class="run-action-wrapper">
  {#if status === 'idle'}
    <button
      type="button"
      class="action-pill idle-pill"
      onclick={handleStart}
      title="Запустить агента (Ctrl+Enter)"
    >
      <div class="icon-ring">
        <Zap size={14} strokeWidth={1.5} />
      </div>
      <span class="action-label">Запустить агента</span>
    </button>
  {:else if status === 'running'}
    <div class="action-pill running-pill" title="Идет генерация ответа">
      <div class="loading-spinner" aria-hidden="true"></div>
      <div class="step-text-wrap">
        {#key currentStepIndex}
          <span class="action-step-text">{presets[currentStepIndex] || 'Рассуждение модели...'}</span>
        {/key}
      </div>
      <button
        type="button"
        class="cancel-btn"
        onclick={handleCancel}
        title="Остановить генерацию"
      >
        <X size={12} strokeWidth={1.5} />
      </button>
    </div>
  {:else if status === 'done'}
    <div class="action-pill done-pill" role="status" aria-live="polite">
      <span class="check-icon-wrap">
        <CheckCircle2 size={14} strokeWidth={1.5} />
      </span>
      <span class="action-done-text">Готово</span>
    </div>
  {/if}
</div>

<style>
  .run-action-wrapper {
    display: inline-flex;
    align-items: center;
  }

  .action-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    font-weight: 500;
    cursor: default;
    border: none;
    user-select: none;
    transition: background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
  }

  /* Idle Pill */
  .idle-pill {
    background: var(--bg-surface);
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
    cursor: pointer;
  }

  .idle-pill:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .icon-ring {
    width: 16px;
    height: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--color-accent-text);
  }

  .action-label {
    white-space: nowrap;
  }

  /* Running State */
  .running-pill {
    background: transparent !important;
    border: none !important;
    padding: 0 !important;
    box-shadow: none !important;
    color: var(--text-primary);
    cursor: default;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .loading-spinner {
    width: 14px;
    height: 14px;
    border: 2px solid var(--border-divider);
    border-top-color: var(--color-accent-text);
    border-radius: 50%;
    animation: spinLoader 0.75s linear infinite;
    flex-shrink: 0;
  }

  @keyframes spinLoader {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .step-text-wrap {
    display: inline-flex;
    align-items: center;
    overflow: hidden;
  }

  .action-step-text {
    color: var(--text-secondary);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    animation: stepFade var(--duration-fast) var(--anim-ease);
    white-space: nowrap;
  }

  @keyframes stepFade {
    from { opacity: 0; transform: translateY(2px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .cancel-btn {
    width: 20px;
    height: 20px;
    border-radius: var(--radius-xs);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
    margin-left: 4px;
  }

  .cancel-btn:hover {
    background: rgba(229, 72, 77, 0.15);
    color: var(--color-danger);
    border-color: rgba(229, 72, 77, 0.3);
  }

  /* Done Pill */
  .done-pill {
    background: transparent !important;
    border: none !important;
    padding: 0 !important;
    box-shadow: none !important;
    color: var(--color-success);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .check-icon-wrap {
    display: flex;
    align-items: center;
    color: var(--color-success);
    animation: fadeIn var(--duration-fast) var(--anim-ease);
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: scale(0.9); }
    to { opacity: 1; transform: scale(1); }
  }

  .action-done-text {
    color: var(--color-success);
    font-weight: 500;
    font-size: 12px;
  }
</style>
