<script lang="ts">
  import Self from './PluginUiNode.svelte';
  import Toggle from './Toggle.svelte';
  import { renderMarkdown } from '../lib/markdown';
  import { Plus, Trash2 } from '@lucide/svelte';

  let {
    node,
    formValues,
    onEvent,
  }: {
    node: any;
    formValues: Record<string, any>;
    onEvent: (type: 'input' | 'change' | 'submit' | 'click', componentId: string, value?: any) => void;
  } = $props();

  const isVisible = $derived(node?.visible !== false);

  function currentVal(): any {
    if (!node?.id) return node?.value ?? node?.default;
    if (formValues[node.id] !== undefined) return formValues[node.id];
    if (node.value !== undefined) return node.value;
    return node.default;
  }

  function kvRows(): Array<{ key: string; value: string }> {
    const val = currentVal();
    return Array.isArray(val) ? val : [];
  }

  function updateKvRow(idx: number, field: 'key' | 'value', val: string) {
    const next = kvRows().map((r, i) => (i === idx ? { ...r, [field]: val } : { ...r }));
    formValues[node.id] = next;
    onEvent('change', node.id, next);
  }

  function addKvRow() {
    const next = [...kvRows(), { key: '', value: '' }];
    formValues[node.id] = next;
    onEvent('change', node.id, next);
  }

  function removeKvRow(idx: number) {
    const next = kvRows().filter((_, i) => i !== idx);
    formValues[node.id] = next;
    onEvent('change', node.id, next);
  }
</script>

{#if node && isVisible}
  {#if node.type === 'card'}
    <div class="ui-card">
      {#if node.title}
        <div class="ui-card-head">
          <h4 class="ui-card-title">{node.title}</h4>
          {#if node.description || node.subtitle}
            <p class="ui-card-desc">{node.description || node.subtitle}</p>
          {/if}
        </div>
      {/if}
      <div class="ui-card-body">
        {#each node.children || [] as child, idx (child?.id ? `${child.id}__${idx}` : idx)}
          <Self node={child} {formValues} {onEvent} />
        {/each}
      </div>
    </div>
  {:else if node.type === 'row'}
    <div
      class="ui-row"
      style:gap="{node.gap ?? 12}px"
      style:align-items={node.align || 'center'}
      style:justify-content={node.justify === 'between' ? 'space-between' : (node.justify || 'flex-start')}
      style:flex-wrap={node.wrap ? 'wrap' : 'nowrap'}
    >
      {#each node.children || [] as child, idx (child?.id ? `${child.id}__${idx}` : idx)}
        <Self node={child} {formValues} {onEvent} />
      {/each}
    </div>
  {:else if node.type === 'column'}
    <div class="ui-column" style:gap="{node.gap ?? 12}px">
      {#each node.children || [] as child, idx (child?.id ? `${child.id}__${idx}` : idx)}
        <Self node={child} {formValues} {onEvent} />
      {/each}
    </div>
  {:else if node.type === 'heading'}
    <h3 class="ui-heading level-{node.level || 3}">{node.text || node.label || ''}</h3>
  {:else if node.type === 'text'}
    <p class="ui-text variant-{node.variant || 'secondary'}" class:mono={node.mono}>
      {node.text || ''}
    </p>
  {:else if node.type === 'markdown'}
    <div class="ui-markdown">
      {@html renderMarkdown(node.content || node.text || '')}
    </div>
  {:else if node.type === 'code'}
    <pre class="ui-code"><code>{node.content || node.text || ''}</code></pre>
  {:else if node.type === 'badge'}
    <span class="ui-badge variant-{node.variant || 'neutral'}">{node.text || node.label || ''}</span>
  {:else if node.type === 'divider'}
    <hr class="ui-divider" />
  {:else if node.type === 'progress'}
    {@const max = node.max ?? 100}
    {@const val = Math.max(0, Math.min(max, Number(currentVal() ?? 0)))}
    <div class="ui-control-block">
      {#if node.label}
        <div class="ui-slider-head">
          <span class="ui-label">{node.label}</span>
          <span class="ui-slider-val">{Math.round((val / (max || 1)) * 100)}%</span>
        </div>
      {/if}
      <div class="ui-progress-track">
        <div class="ui-progress-fill" style:width="{(val / (max || 1)) * 100}%"></div>
      </div>
    </div>
  {:else if node.type === 'toggle'}
    <div class="ui-control-row" class:is-disabled={node.disabled}>
      <div class="ui-label-col">
        <span class="ui-label">{node.label}</span>
        {#if node.description}
          <span class="ui-desc">{node.description}</span>
        {/if}
        {#if node.error}
          <span class="ui-error-msg">{node.error}</span>
        {/if}
      </div>
      <Toggle
        checked={Boolean(currentVal())}
        disabled={Boolean(node.disabled)}
        onchange={() => {
          const next = !Boolean(currentVal());
          formValues[node.id] = next;
          onEvent('change', node.id, next);
        }}
      />
    </div>
  {:else if node.type === 'slider'}
    <div class="ui-control-block" class:is-disabled={node.disabled}>
      <div class="ui-slider-head">
        <span class="ui-label">{node.label}</span>
        <span class="ui-slider-val">
          {currentVal() ?? 0}{node.unit ? ' ' + node.unit : ''}
        </span>
      </div>
      {#if node.description}
        <span class="ui-desc">{node.description}</span>
      {/if}
      <input
        type="range"
        min={node.min ?? 0}
        max={node.max ?? 100}
        step={node.step ?? 1}
        disabled={Boolean(node.disabled)}
        value={currentVal() ?? 0}
        oninput={(e) => {
          const v = parseFloat(e.currentTarget.value);
          formValues[node.id] = v;
          onEvent('input', node.id, v);
        }}
        onchange={(e) => {
          const v = parseFloat(e.currentTarget.value);
          formValues[node.id] = v;
          onEvent('change', node.id, v);
        }}
        class="ui-slider"
      />
      {#if node.error}
        <span class="ui-error-msg">{node.error}</span>
      {/if}
    </div>
  {:else if node.type === 'select'}
    <div class="ui-control-block" class:is-disabled={node.disabled}>
      {#if node.label}
        <label for={`ui-sel-${node.id}`} class="ui-label">{node.label}</label>
      {/if}
      {#if node.description}
        <span class="ui-desc">{node.description}</span>
      {/if}
      <select
        id={`ui-sel-${node.id}`}
        class="ui-select"
        class:has-error={Boolean(node.error)}
        disabled={Boolean(node.disabled)}
        value={currentVal() ?? ''}
        onchange={(e) => {
          const v = e.currentTarget.value;
          formValues[node.id] = v;
          onEvent('change', node.id, v);
        }}
      >
        {#each node.options || [] as opt}
          <option value={opt.value}>{opt.label}</option>
        {/each}
      </select>
      {#if node.error}
        <span class="ui-error-msg">{node.error}</span>
      {/if}
    </div>
  {:else if node.type === 'input'}
    <div class="ui-control-block" class:is-disabled={node.disabled}>
      {#if node.label}
        <label for={`ui-in-${node.id}`} class="ui-label">{node.label}</label>
      {/if}
      {#if node.description}
        <span class="ui-desc">{node.description}</span>
      {/if}
      <input
        id={`ui-in-${node.id}`}
        type={node.inputType || 'text'}
        class="ui-input"
        class:has-error={Boolean(node.error)}
        placeholder={node.placeholder || ''}
        disabled={Boolean(node.disabled)}
        maxlength={node.maxLength}
        min={node.min}
        max={node.max}
        step={node.step}
        value={currentVal() ?? ''}
        oninput={(e) => {
          const raw = e.currentTarget.value;
          const v = node.inputType === 'number' ? (raw === '' ? '' : Number(raw)) : raw;
          formValues[node.id] = v;
          onEvent('input', node.id, v);
        }}
        onchange={(e) => {
          const raw = e.currentTarget.value;
          const v = node.inputType === 'number' ? (raw === '' ? '' : Number(raw)) : raw;
          formValues[node.id] = v;
          onEvent('change', node.id, v);
        }}
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            onEvent('submit', node.id, currentVal());
          }
        }}
      />
      {#if node.error}
        <span class="ui-error-msg">{node.error}</span>
      {/if}
    </div>
  {:else if node.type === 'textarea'}
    <div class="ui-control-block" class:is-disabled={node.disabled}>
      {#if node.label}
        <label for={`ui-ta-${node.id}`} class="ui-label">{node.label}</label>
      {/if}
      {#if node.description}
        <span class="ui-desc">{node.description}</span>
      {/if}
      <textarea
        id={`ui-ta-${node.id}`}
        rows={node.rows || 4}
        class="ui-textarea"
        class:has-error={Boolean(node.error)}
        placeholder={node.placeholder || ''}
        disabled={Boolean(node.disabled)}
        maxlength={node.maxLength}
        value={currentVal() ?? ''}
        oninput={(e) => {
          const v = e.currentTarget.value;
          formValues[node.id] = v;
          onEvent('input', node.id, v);
        }}
        onchange={(e) => {
          const v = e.currentTarget.value;
          formValues[node.id] = v;
          onEvent('change', node.id, v);
        }}
      ></textarea>
      {#if node.error}
        <span class="ui-error-msg">{node.error}</span>
      {/if}
    </div>
  {:else if node.type === 'color_picker'}
    <div class="ui-control-row" class:is-disabled={node.disabled}>
      <div class="ui-label-col">
        <span class="ui-label">{node.label || 'Цвет'}</span>
        {#if node.description}
          <span class="ui-desc">{node.description}</span>
        {/if}
      </div>
      <div class="ui-color-wrap">
        <input
          type="color"
          class="ui-color-input"
          disabled={Boolean(node.disabled)}
          value={currentVal() || '#3b82f6'}
          onchange={(e) => {
            const v = e.currentTarget.value;
            formValues[node.id] = v;
            onEvent('change', node.id, v);
          }}
        />
        <span class="ui-color-hex">{currentVal() || '#3b82f6'}</span>
      </div>
    </div>
  {:else if node.type === 'button'}
    <button
      type="button"
      class="ui-btn variant-{node.variant || 'secondary'}"
      disabled={Boolean(node.disabled)}
      onclick={() => onEvent('click', node.id)}
    >
      {node.label || node.text || 'Выполнить'}
    </button>
  {:else if node.type === 'key_value_table'}
    <div class="ui-control-block" class:is-disabled={node.disabled}>
      {#if node.label}
        <div class="ui-kv-head">
          <span class="ui-label">{node.label}</span>
          <button
            type="button"
            class="ui-kv-add"
            disabled={Boolean(node.disabled)}
            onclick={addKvRow}
          >
            <Plus size={12} />
            <span>Добавить</span>
          </button>
        </div>
      {/if}
      {#if node.description}
        <span class="ui-desc">{node.description}</span>
      {/if}
      <div class="ui-kv-list">
        {#each kvRows() as row, idx (idx)}
          <div class="ui-kv-row">
            <input
              type="text"
              class="ui-input ui-kv-input"
              placeholder={node.keyPlaceholder || 'Ключ'}
              disabled={Boolean(node.disabled)}
              value={row.key}
              oninput={(e) => updateKvRow(idx, 'key', e.currentTarget.value)}
            />
            <input
              type="text"
              class="ui-input ui-kv-input"
              placeholder={node.valuePlaceholder || 'Значение'}
              disabled={Boolean(node.disabled)}
              value={row.value}
              oninput={(e) => updateKvRow(idx, 'value', e.currentTarget.value)}
            />
            <button
              type="button"
              class="ui-kv-del"
              disabled={Boolean(node.disabled)}
              onclick={() => removeKvRow(idx)}
              aria-label="Удалить строку"
            >
              <Trash2 size={13} />
            </button>
          </div>
        {/each}
      </div>
    </div>
  {/if}
{/if}

<style>
  .ui-card {
    background-color: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .ui-card-head {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ui-card-title {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .ui-card-desc {
    font-size: 12px;
    color: var(--text-secondary);
    margin: 0;
  }

  .ui-card-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .ui-row {
    display: flex;
    flex-direction: row;
    width: 100%;
  }

  .ui-column {
    display: flex;
    flex-direction: column;
    width: 100%;
  }

  .ui-heading {
    margin: 0;
    color: var(--text-primary);
    font-weight: 600;
    letter-spacing: -0.015em;
  }

  .ui-heading.level-1 { font-size: 18px; }
  .ui-heading.level-2 { font-size: 15px; }
  .ui-heading.level-3 { font-size: 13.5px; }
  .ui-heading.level-4 { font-size: 12.5px; }

  .ui-text {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .ui-text.mono {
    font-family: var(--font-mono);
  }

  .ui-text.variant-primary { color: var(--text-primary); }
  .ui-text.variant-muted { color: var(--text-muted); }
  .ui-text.variant-success { color: var(--color-success); }
  .ui-text.variant-warning { color: var(--color-warning); }
  .ui-text.variant-danger { color: var(--color-danger); }

  .ui-markdown {
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-secondary);
  }

  .ui-markdown :global(p) {
    margin: 0 0 8px;
  }

  .ui-markdown :global(p:last-child) {
    margin-bottom: 0;
  }

  .ui-code {
    margin: 0;
    padding: 12px;
    border-radius: 8px;
    background: var(--bg-window);
    border: 1px solid var(--border-divider);
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-primary);
    overflow-x: auto;
  }

  .ui-badge {
    display: inline-flex;
    align-items: center;
    padding: 2px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    font-size: 11px;
    font-weight: 500;
    background: var(--bg-card);
    color: var(--text-secondary);
    width: fit-content;
  }

  .ui-badge.variant-accent {
    color: var(--color-accent);
  }

  .ui-badge.variant-success {
    color: var(--color-success);
  }

  .ui-badge.variant-warning {
    color: var(--color-warning);
  }

  .ui-badge.variant-danger {
    color: var(--color-danger);
  }

  .ui-divider {
    border: none;
    border-top: 1px solid var(--border-divider);
    margin: 4px 0;
  }

  .ui-control-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .ui-control-block {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
  }

  .is-disabled {
    opacity: 0.55;
  }

  .ui-label-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ui-label {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .ui-desc {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.4;
  }

  .ui-error-msg {
    font-size: 11.5px;
    color: var(--color-danger);
    font-weight: 500;
  }

  .ui-slider-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .ui-slider-val {
    font-size: 12px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-primary);
    font-weight: 500;
  }

  .ui-slider {
    width: 100%;
    accent-color: var(--color-accent);
    cursor: pointer;
  }

  .ui-progress-track {
    width: 100%;
    height: 6px;
    border-radius: 99px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    overflow: hidden;
  }

  .ui-progress-fill {
    height: 100%;
    background: var(--color-accent);
    border-radius: 99px;
    transition: width 160ms ease;
  }

  .ui-select,
  .ui-input,
  .ui-textarea {
    width: 100%;
    padding: 8px 12px;
    background-color: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 8px;
    color: var(--text-primary);
    font-size: 13px;
    font-family: inherit;
    outline: none;
    transition: border-color 140ms ease;
  }

  .ui-select:focus,
  .ui-input:focus,
  .ui-textarea:focus {
    border-color: var(--border-hover);
  }

  .ui-select.has-error,
  .ui-input.has-error,
  .ui-textarea.has-error {
    border-color: var(--color-danger);
  }

  .ui-textarea {
    resize: vertical;
    line-height: 1.5;
  }

  .ui-color-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ui-color-input {
    width: 32px;
    height: 24px;
    border: 1px solid var(--border-divider);
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
    padding: 0;
  }

  .ui-color-hex {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-secondary);
  }

  .ui-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-primary);
    width: fit-content;
    transition: background-color 140ms ease, border-color 140ms ease;
  }

  .ui-btn:hover:not(:disabled) {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .ui-btn.variant-primary {
    background: var(--color-accent);
    border-color: var(--color-accent);
    color: #fff;
  }

  .ui-btn.variant-primary:hover:not(:disabled) {
    filter: brightness(1.06);
  }

  .ui-btn.variant-danger {
    color: var(--color-danger);
    border-color: rgba(239, 68, 68, 0.35);
  }

  .ui-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .ui-kv-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .ui-kv-add {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-secondary);
    font-size: 11.5px;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease;
  }

  .ui-kv-add:hover:not(:disabled) {
    color: var(--text-primary);
    background: var(--bg-elevated);
  }

  .ui-kv-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ui-kv-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ui-kv-input {
    flex: 1;
  }

  .ui-kv-del {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: color 140ms ease, border-color 140ms ease;
  }

  .ui-kv-del:hover:not(:disabled) {
    border-color: rgba(239, 68, 68, 0.35);
    color: var(--color-danger);
  }
</style>
