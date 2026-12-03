<script lang="ts">
  import {
    Bot,
    Wrench,
    TrendingUp,
    ArrowUpRight,
    MessageSquareCode,
  } from '@lucide/svelte';

  export interface PromptCardItem {
    id: string;
    title: string;
    description: string;
    icon: any;
    tag: string;
    prompt: string;
  }

  let {
    onSelect,
  }: {
    onSelect: (prompt: string) => void;
  } = $props();

  const cards: PromptCardItem[] = [
    {
      id: 'quickjs-bot',
      title: 'Автоответчик QuickJS',
      description: 'Сгенерировать безопасный изолированный скрипт для мгновенной выдачи заказов FunPay',
      icon: MessageSquareCode,
      tag: 'Скрипт',
      prompt: 'Напиши для меня плагин QuickJS для Noctilun, который автоматически отправляет данные товара покупателю после подтверждения оплаты заказа на FunPay.',
    },
    {
      id: 'mcp-audit',
      title: 'Аудит MCP серверов',
      description: 'Проверить состояние и доступные инструменты локальных MCP сервисов',
      icon: Wrench,
      tag: 'MCP Tools',
      prompt: 'Проверь список подключенных локальных MCP серверов, какие инструменты доступны и как получить список последних чатов через funpay_get_chats.',
    },
    {
      id: 'chat-analyzer',
      title: 'Анализ покупателей',
      description: 'Изучить историю переписок, выделить частые проблемы и собрать FAQ',
      icon: Bot,
      tag: 'Аналитика',
      prompt: 'Проанализируй чаты с покупателями за эту неделю, выдели топ 3 вопроса и подготовь рекомендации для шаблонов быстрых ответов.',
    },
    {
      id: 'market-price',
      title: 'Мониторинг лотов',
      description: 'Аудит ценообразования и автоматическая проверка актуальности лотов',
      icon: TrendingUp,
      tag: 'Маркет',
      prompt: 'Помоги составить алгоритм для мониторинга конкурентов в моей категории и своевременного поднятия лотов на FunPay.',
    },
  ];
</script>

<div class="cards-grid">
  {#each cards as card (card.id)}
    {@const Icon = card.icon}
    <button
      type="button"
      class="prompt-card"
      onclick={() => onSelect(card.prompt)}
    >
      <div class="card-top-row">
        <div class="card-icon-slot">
          <Icon size={18} strokeWidth={1.5} class="card-icon" />
        </div>
        <div class="tag-and-arrow">
          <span class="card-tag">{card.tag}</span>
          <div class="arrow-pill">
            <ArrowUpRight size={14} strokeWidth={1.5} />
          </div>
        </div>
      </div>

      <div class="card-body">
        <h4 class="card-title">{card.title}</h4>
        <p class="card-desc">{card.description}</p>
      </div>
    </button>
  {/each}
</div>

<style>
  .cards-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 16px;
    width: 100%;
    max-width: 960px;
    margin: 0 auto;
  }

  .prompt-card {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-height: 140px;
    padding: 16px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-md);
    cursor: pointer;
    text-align: left;
    overflow: hidden;
    user-select: none;
    box-shadow: var(--shadow-sm);
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                box-shadow var(--duration-fast) var(--anim-ease);
  }

  .prompt-card:hover {
    background: var(--bg-surface);
    border-color: var(--border-hover);
    box-shadow: var(--shadow-card-hover);
  }

  .prompt-card:active {
    transform: scale(0.985);
  }

  .card-top-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
    position: relative;
    z-index: 2;
  }

  .card-icon-slot {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--color-accent-text);
  }

  .tag-and-arrow {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .card-tag {
    font-size: 11px;
    font-family: var(--font-mono);
    font-weight: 500;
    padding: 2px 8px;
    border-radius: var(--radius-xs);
    background: var(--bg-surface);
    color: var(--text-muted);
    border: 1px solid var(--border-subtle);
    font-variant-numeric: tabular-nums;
  }

  .arrow-pill {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    transition: color var(--duration-fast) var(--anim-ease),
                background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease);
  }

  .prompt-card:hover .arrow-pill {
    color: var(--text-primary);
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .card-body {
    position: relative;
    z-index: 2;
  }

  .card-title {
    font-size: 14px;
    font-weight: 500;
    color: var(--text-primary);
    margin-bottom: 4px;
  }

  .card-desc {
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-secondary);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
