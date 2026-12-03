<script lang="ts">
  import { onDestroy } from 'svelte';
  import { ChevronLeft, ChevronRight, Sparkles, X, Check } from '@lucide/svelte';
  import { toastStore } from '../lib/toast.svelte';

  let {
    isOpen = $bindable(false),
    activeRoute = $bindable('chats'),
  }: {
    isOpen: boolean;
    activeRoute: string;
  } = $props();

  interface TourStep {
    selector: string;
    route?: string;
    title: string;
    description: string;
    badge: string;
  }

  const steps: TourStep[] = [
    {
      selector: '[aria-label="Чаты"]',
      route: 'chats',
      badge: 'Шаг 1 из 6',
      title: 'Диалоги и CRM',
      description: 'Все чаты с покупателями, история заказов, заметки о клиентах и быстрые теги собраны в одном удобном окне.',
    },
    {
      selector: '[aria-label="Ассистент"]',
      route: 'demo',
      badge: 'Шаг 2 из 6',
      title: 'Локальный ИИ-ассистент',
      description: 'Генерация ответов и помощь в диалогах работают локально через LM Studio или Ollama без отправки данных в облако.',
    },
    {
      selector: '[aria-label="Плагины"]',
      route: 'plugins',
      badge: 'Шаг 3 из 6',
      title: 'Плагины и автоматизация',
      description: 'Подключайте сценарии автовыдачи и уведомлений в изолированной песочнице QuickJS без риска для системы.',
    },
    {
      selector: '[aria-label="Статистика"]',
      route: 'stats',
      badge: 'Шаг 4 из 6',
      title: 'Аналитика магазина',
      description: 'Отслеживайте продажи, выручку и активность покупателей по дням и категориям.',
    },
    {
      selector: '[aria-label="Профиль"]',
      route: 'profile',
      badge: 'Шаг 5 из 6',
      title: 'Профиль и аккаунты',
      description: 'Управляйте подключёнными аккаунтами FunPay, проверяйте статус сессии и быстро переключайтесь между магазинами.',
    },
    {
      selector: '[aria-label="Интерфейс и оформление"]',
      route: 'chats',
      badge: 'Шаг 6 из 6',
      title: 'Темы и кастомизация',
      description: 'Нажмите на логотип Noctilun в любое время, чтобы выбрать тему, акцентный цвет и стиль оформления.',
    },
  ];

  let currentIndex = $state(0);
  let targetRect = $state<{ top: number; left: number; width: number; height: number } | null>(null);
  let resizeObserver: ResizeObserver | null = null;
  let measureRaf = 0;

  const currentStep = $derived(steps[currentIndex]);

  function measureTarget() {
    if (!isOpen) return;
    const step = steps[currentIndex];
    if (!step) return;
    const el = document.querySelector(step.selector) as HTMLElement | null;
    if (!el) {
      targetRect = null;
      return;
    }
    const rect = el.getBoundingClientRect();
    const pad = 6;
    targetRect = {
      top: rect.top - pad,
      left: rect.left - pad,
      width: rect.width + pad * 2,
      height: rect.height + pad * 2,
    };
  }

  function scheduleMeasure() {
    if (measureRaf) cancelAnimationFrame(measureRaf);
    measureRaf = requestAnimationFrame(() => {
      measureTarget();
    });
  }

  $effect(() => {
    if (isOpen) {
      currentIndex = 0;
      const firstRoute = steps[0]?.route;
      if (firstRoute) activeRoute = firstRoute;
      scheduleMeasure();
    } else {
      targetRect = null;
    }
  });

  $effect(() => {
    if (!isOpen) return;
    const step = steps[currentIndex];
    if (step?.route && activeRoute !== step.route) {
      activeRoute = step.route;
    }
    scheduleMeasure();
  });

  $effect(() => {
    if (!isOpen) return;
    const onResize = () => scheduleMeasure();
    window.addEventListener('resize', onResize);
    resizeObserver = new ResizeObserver(() => scheduleMeasure());
    resizeObserver.observe(document.body);
    return () => {
      window.removeEventListener('resize', onResize);
      resizeObserver?.disconnect();
      resizeObserver = null;
    };
  });

  onDestroy(() => {
    if (measureRaf) cancelAnimationFrame(measureRaf);
    resizeObserver?.disconnect();
  });

  function nextStep() {
    if (currentIndex < steps.length - 1) {
      currentIndex += 1;
    } else {
      finishTour(true);
    }
  }

  function prevStep() {
    if (currentIndex > 0) {
      currentIndex -= 1;
    }
  }

  function finishTour(completed: boolean) {
    isOpen = false;
    activeRoute = 'chats';
    if (completed) {
      toastStore.success('Обучение завершено! Приятной работы в Noctilun.', 'Готово');
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!isOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      finishTour(false);
    } else if (e.key === 'ArrowRight' || e.key === 'Enter') {
      e.preventDefault();
      nextStep();
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      prevStep();
    }
  }

  const cardStyle = $derived.by(() => {
    if (!targetRect) {
      return 'top: 50%; left: 50%; transform: translate(-50%, -50%);';
    }
    const cardHeight = 220;
    const idealTop = targetRect.top + targetRect.height / 2 - cardHeight / 2;
    const clampedTop = Math.max(20, Math.min(window.innerHeight - cardHeight - 20, idealTop));
    const left = targetRect.left + targetRect.width + 18;
    return `top: ${Math.round(clampedTop)}px; left: ${Math.round(left)}px;`;
  });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
  <div class="tour-root" role="dialog" aria-modal="true" aria-label="Обучение Noctilun">
    <!-- Click-blocking backdrop when no target rect -->
    {#if !targetRect}
      <div class="tour-fallback-backdrop"></div>
    {:else}
      <div
        class="tour-spotlight"
        style="top: {targetRect.top}px; left: {targetRect.left}px; width: {targetRect.width}px; height: {targetRect.height}px;"
      ></div>
    {/if}

    <div class="tour-card" style={cardStyle}>
      <div class="tour-card-header">
        <span class="tour-badge">
          <Sparkles size={11} />
          <span>{currentStep.badge}</span>
        </span>
        <button
          type="button"
          class="tour-close-btn"
          onclick={() => finishTour(false)}
          title="Завершить обучение"
          aria-label="Закрыть обучение"
        >
          <X size={14} />
        </button>
      </div>

      <h3 class="tour-title">{currentStep.title}</h3>
      <p class="tour-desc">{currentStep.description}</p>

      <div class="tour-dots" aria-hidden="true">
        {#each steps as _, idx}
          <button
            type="button"
            class="tour-dot"
            class:is-active={idx === currentIndex}
            onclick={() => (currentIndex = idx)}
            aria-label={`Перейти к шагу ${idx + 1}`}
          ></button>
        {/each}
      </div>

      <div class="tour-actions">
        <button
          type="button"
          class="tour-skip-link"
          onclick={() => finishTour(false)}
        >
          Пропустить
        </button>

        <div class="tour-nav-group">
          {#if currentIndex > 0}
            <button
              type="button"
              class="tour-back-btn"
              onclick={prevStep}
              aria-label="Предыдущий шаг"
            >
              <ChevronLeft size={15} />
            </button>
          {/if}

          <button
            type="button"
            class="tour-next-btn"
            onclick={nextStep}
          >
            {#if currentIndex === steps.length - 1}
              <Check size={14} />
              <span>Готово</span>
            {:else}
              <span>Далее</span>
              <ChevronRight size={14} />
            {/if}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .tour-root {
    position: fixed;
    inset: 0;
    z-index: 10000;
    pointer-events: auto;
    animation: tourFadeIn 240ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  @keyframes tourFadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .tour-fallback-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(8, 10, 14, 0.62);
    backdrop-filter: blur(4px);
  }

  .tour-spotlight {
    position: fixed;
    border-radius: 14px;
    box-shadow:
      0 0 0 9999px rgba(8, 10, 14, 0.62),
      0 0 0 2px var(--color-accent),
      0 0 24px color-mix(in srgb, var(--color-accent) 38%, transparent);
    pointer-events: none;
    transition:
      top 320ms cubic-bezier(0.22, 1, 0.36, 1),
      left 320ms cubic-bezier(0.22, 1, 0.36, 1),
      width 320ms cubic-bezier(0.22, 1, 0.36, 1),
      height 320ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .tour-card {
    position: fixed;
    width: 332px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 18px;
    padding: 18px 20px;
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    gap: 10px;
    transition:
      top 320ms cubic-bezier(0.22, 1, 0.36, 1),
      left 320ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .tour-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .tour-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-size: 11px;
    font-weight: 600;
  }

  .tour-close-btn {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease;
  }

  .tour-close-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .tour-title {
    margin: 2px 0 0 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: -0.01em;
  }

  .tour-desc {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.48;
    color: var(--text-secondary);
  }

  .tour-dots {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
  }

  .tour-dot {
    width: 6px;
    height: 6px;
    padding: 0;
    border: none;
    border-radius: 999px;
    background: var(--border-divider);
    cursor: pointer;
    transition: width 220ms cubic-bezier(0.22, 1, 0.36, 1), background 200ms ease;
  }

  .tour-dot.is-active {
    width: 18px;
    background: var(--color-accent);
  }

  .tour-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 6px;
    padding-top: 10px;
    border-top: 1px solid var(--border-subtle);
  }

  .tour-skip-link {
    background: transparent;
    border: none;
    padding: 4px 2px;
    font-size: 12px;
    color: var(--text-muted);
    cursor: pointer;
    transition: color 0.16s ease;
  }

  .tour-skip-link:hover {
    color: var(--text-primary);
  }

  .tour-nav-group {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tour-back-btn {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background 0.16s ease;
  }

  .tour-back-btn:hover {
    background: var(--bg-elevated);
  }

  .tour-next-btn {
    height: 32px;
    padding: 0 13px;
    border-radius: 9px;
    background: var(--color-accent);
    color: #ffffff;
    border: none;
    font-size: 12.5px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
    transition: background 0.16s ease, transform 0.14s ease;
  }

  .tour-next-btn:hover {
    background: var(--color-accent-hover);
    transform: translateY(-1px);
  }
</style>
