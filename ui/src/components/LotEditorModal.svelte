<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import {
    fetchLotEditForm,
    saveLotForm,
    deleteFunPayLot,
    generateLotWithAi,
    type FunPayLotEditForm,
    type FunPayLotFormField,
  } from '../lib/lots';
  import { toastStore } from '../lib/toast.svelte';
  import Toggle from './Toggle.svelte';
  import PrimaryButton from './PrimaryButton.svelte';
  import SecondaryButton from './SecondaryButton.svelte';
  import GlassSelect from './GlassSelect.svelte';
  import {
    X,
    Sparkles,
    Save,
    Trash2,
    Copy,
    ExternalLink,
    Loader2,
    Languages,
    Wand2,
  } from '@lucide/svelte';

  let {
    open = $bindable(false),
    offerId = null,
    nodeId = null,
    categoryHint = '',
    onSaved,
  }: {
    open?: boolean;
    offerId?: string | null;
    nodeId?: string | null;
    categoryHint?: string;
    onSaved?: () => void;
  } = $props();

  let isLoading = $state(false);
  let loadError = $state<string | null>(null);
  let formMeta = $state<FunPayLotEditForm | null>(null);
  let values = $state<Record<string, string>>({});
  let formFields = $state<FunPayLotFormField[]>([]);
  let isCloneMode = $state(false);

  let isSaving = $state(false);
  let isDeleting = $state(false);
  let confirmDelete = $state(false);

  // AI Generator state
  let aiIdea = $state('');
  let aiDetails = $state('');
  let aiTone = $state<'sales' | 'concise' | 'premium'>('sales');
  let isGeneratingAi = $state(false);
  let activeLangTab = $state<'ru' | 'en'>('ru');

  $effect(() => {
    if (open) {
      confirmDelete = false;
      isCloneMode = false;
      aiIdea = '';
      aiDetails = '';
      void loadForm();
    }
  });

  async function loadForm() {
    isLoading = true;
    loadError = null;
    formMeta = null;
    try {
      const loaded = await fetchLotEditForm({ offerId, nodeId });
      formMeta = loaded;
      formFields = loaded.fields;
      values = { ...loaded.raw_fields };
      if (!aiIdea.trim()) {
        aiIdea =
          values['fields[summary][ru]'] ||
          values['fields[name][ru]'] ||
          '';
      }
    } catch (e: any) {
      loadError = String(e?.message || e);
    } finally {
      isLoading = false;
    }
  }

  function setFieldValue(name: string, val: string) {
    values = { ...values, [name]: val };
  }

  function getSummaryKey(lang: 'ru' | 'en'): string {
    if (`fields[summary][${lang}]` in values) return `fields[summary][${lang}]`;
    if (`fields[name][${lang}]` in values) return `fields[name][${lang}]`;
    return `fields[summary][${lang}]`;
  }

  const TEXT_FIELD_NAMES = new Set([
    'fields[summary][ru]',
    'fields[summary][en]',
    'fields[name][ru]',
    'fields[name][en]',
    'fields[desc][ru]',
    'fields[desc][en]',
    'fields[payment_msg][ru]',
    'fields[payment_msg][en]',
  ]);

  const COMMERCE_FIELD_NAMES = new Set([
    'price',
    'amount',
    'active',
    'auto_delivery',
    'secrets',
  ]);

  function extractBracketFieldId(name: string): string {
    if (name.startsWith('fields[')) {
      const end = name.indexOf(']', 7);
      if (end > 7) return name.slice(7, end);
    }
    return name;
  }

  function getFieldId(field: FunPayLotFormField): string {
    return field.field_id || extractBracketFieldId(field.name);
  }

  function isFieldActive(
    field: FunPayLotFormField,
    vals: Record<string, string>,
    allFields: FunPayLotFormField[],
    visited = new Set<string>()
  ): boolean {
    const conds = field.conditions;
    if (!conds || conds.length === 0) return true;
    if (visited.has(field.name)) return true;

    const nextVisited = new Set(visited);
    nextVisited.add(field.name);

    // FunPay's Lots.updateLotFields evaluates conditions with OR semantics:
    // if ANY condition entry `{ id, list }` matches the active parent value, the field is shown.
    return conds.some((cond) => {
      const parent = allFields.find(
        (f) =>
          getFieldId(f) === cond.id ||
          extractBracketFieldId(f.name) === cond.id ||
          f.name === cond.id
      );
      if (!parent) return true;
      if (!isFieldActive(parent, vals, allFields, nextVisited)) return false;

      const rawVal = vals[parent.name] ?? '';
      const rawLower = rawVal.trim().toLowerCase();

      let labelLower = '';
      if (parent.options && parent.options.length > 0) {
        const matchedOpt = parent.options.find((o) => o.value === rawVal);
        if (matchedOpt) labelLower = matchedOpt.label.trim().toLowerCase();
      }

      const candidates = new Set<string>([rawLower]);
      if (labelLower) candidates.add(labelLower);
      if (parent.field_type === 'checkbox') {
        if (rawLower === 'on' || rawLower === '1' || rawLower === 'true') {
          candidates.add('on');
          candidates.add('1');
          candidates.add('true');
          candidates.add('yes');
          candidates.add('да');
        } else {
          candidates.add('');
          candidates.add('0');
          candidates.add('false');
        }
      }

      return cond.list.some((item) => candidates.has(String(item).trim().toLowerCase()));
    });
  }

  const categorySpecificFields = $derived(
    formFields.filter(
      (f) => !TEXT_FIELD_NAMES.has(f.name) && !COMMERCE_FIELD_NAMES.has(f.name)
    )
  );

  const visibleCategoryFields = $derived(
    categorySpecificFields.filter((f) => isFieldActive(f, values, formFields))
  );

  const hasTextFields = $derived(
    formFields.some((f) => TEXT_FIELD_NAMES.has(f.name))
  );

  const isAutoDeliveryOn = $derived(values['auto_delivery'] === 'on');

  async function handleAiGenerate(mode: 'full' | 'improve' | 'translate') {
    if (isGeneratingAi) return;
    const sumRuKey = getSummaryKey('ru');
    const sumEnKey = getSummaryKey('en');

    if (
      mode === 'full' &&
      !aiIdea.trim() &&
      !aiDetails.trim() &&
      !(values[sumRuKey] || '').trim() &&
      !(values['fields[desc][ru]'] || '').trim()
    ) {
      toastStore.warning('Укажите идею или описание товара для генерации через ИИ', 'ИИ-генератор');
      return;
    }

    isGeneratingAi = true;
    try {
      const generated = await generateLotWithAi({
        idea: aiIdea,
        details: aiDetails,
        categoryName: formMeta?.category_name || categoryHint || 'FunPay',
        mode,
        tone: aiTone,
        currentValues: {
          summary_ru: values[sumRuKey] || '',
          summary_en: values[sumEnKey] || '',
          desc_ru: values['fields[desc][ru]'] || '',
          desc_en: values['fields[desc][en]'] || '',
          payment_msg_ru: values['fields[payment_msg][ru]'] || '',
          payment_msg_en: values['fields[payment_msg][en]'] || '',
        },
      });

      const next = { ...values };
      if (generated.summary_ru !== undefined) next[sumRuKey] = generated.summary_ru;
      if (generated.summary_en !== undefined) next[sumEnKey] = generated.summary_en;
      if (generated.desc_ru !== undefined) next['fields[desc][ru]'] = generated.desc_ru;
      if (generated.desc_en !== undefined) next['fields[desc][en]'] = generated.desc_en;
      if (generated.payment_msg_ru !== undefined) next['fields[payment_msg][ru]'] = generated.payment_msg_ru;
      if (generated.payment_msg_en !== undefined) next['fields[payment_msg][en]'] = generated.payment_msg_en;
      values = next;

      if (mode === 'translate') activeLangTab = 'en';
      toastStore.success('Поля лота заполнены с помощью ИИ', 'ИИ-генератор');
    } catch (e: any) {
      toastStore.error(String(e?.message || e), 'Ошибка ИИ');
    } finally {
      isGeneratingAi = false;
    }
  }

  function handleDuplicateAsNew() {
    isCloneMode = true;
    values = {
      ...values,
      offer_id: '0',
    };
    toastStore.info('Режим создания копии — при сохранении создастся новый лот', 'Редактор лотов');
  }

  async function handleSave() {
    if (isSaving || !formMeta) return;
    isSaving = true;
    try {
      const payload = { ...values };
      for (const f of formFields) {
        if ((f.conditions?.length ?? 0) > 0 && !isFieldActive(f, values, formFields)) {
          delete payload[f.name];
        }
      }
      if (isCloneMode) {
        payload.offer_id = '0';
      }
      const res = await saveLotForm(payload);
      toastStore.success(
        res.message || (payload.offer_id === '0' ? 'Новый лот создан на FunPay' : 'Изменения лота сохранены'),
        'FunPay'
      );
      open = false;
      onSaved?.();
    } catch (e: any) {
      toastStore.error(String(e?.message || e), 'Ошибка сохранения лота');
    } finally {
      isSaving = false;
    }
  }

  async function handleDelete() {
    const idToDelete = formMeta?.offer_id;
    if (!idToDelete || idToDelete === '0' || isDeleting) return;
    isDeleting = true;
    try {
      await deleteFunPayLot(idToDelete);
      toastStore.info(`Лот #${idToDelete} удалён с FunPay`, 'Удалено');
      open = false;
      onSaved?.();
    } catch (e: any) {
      toastStore.error(String(e?.message || e), 'Ошибка удаления');
    } finally {
      isDeleting = false;
    }
  }
</script>

{#if open}
  <div
    class="lot-modal-backdrop"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) open = false;
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') open = false;
    }}
  >
    <div class="lot-modal-sheet">
      <!-- Header -->
      <header class="lot-modal-head">
        <div class="head-meta">
          <div class="head-badges">
            <span class="cat-badge">{formMeta?.category_name || categoryHint || 'Категория FunPay'}</span>
            {#if isCloneMode || !offerId || offerId === '0' || formMeta?.offer_id === '0'}
              <span class="mode-badge new">Новый лот</span>
            {:else}
              <span class="mode-badge">Лот #{formMeta?.offer_id || offerId}</span>
            {/if}
          </div>
          <h3 class="head-title">
            {#if isCloneMode || !offerId || offerId === '0' || formMeta?.offer_id === '0'}
              Создание лота FunPay
            {:else}
              Редактор лота FunPay
            {/if}
          </h3>
        </div>

        <div class="head-actions">
          {#if formMeta?.offer_id && formMeta.offer_id !== '0'}
            <button
              type="button"
              class="icon-pill-btn"
              onclick={() => invoke('open_external_url', { url: `https://funpay.com/lots/offerEdit?offer=${formMeta?.offer_id}` })}
              title="Открыть редактор на сайте FunPay"
            >
              <ExternalLink size={14} />
            </button>
          {/if}
          <button type="button" class="icon-pill-btn" onclick={() => (open = false)} aria-label="Закрыть">
            <X size={15} />
          </button>
        </div>
      </header>

      <!-- Body -->
      <div class="lot-modal-body">
        {#if isLoading}
          <div class="center-state">
            <Loader2 size={22} class="spin-ico" />
            <span>Загружаем реальную форму категории с FunPay...</span>
          </div>
        {:else if loadError}
          <div class="error-box">
            <strong>Не удалось загрузить форму FunPay</strong>
            <p>{loadError}</p>
            <SecondaryButton size="sm" onclick={loadForm}>Повторить</SecondaryButton>
          </div>
        {:else if formMeta}
          <!-- AI Assistant Generator Card -->
          <section class="ai-lot-card">
            <div class="ai-card-head">
              <div class="ai-title-wrap">
                <Sparkles size={15} class="ai-spark" />
                <span>ИИ-генератор оформления лота</span>
              </div>
              <div class="ai-tone-pills">
                <button type="button" class="tone-pill" class:active={aiTone === 'sales'} onclick={() => (aiTone = 'sales')}>Продающий</button>
                <button type="button" class="tone-pill" class:active={aiTone === 'concise'} onclick={() => (aiTone = 'concise')}>Краткий</button>
                <button type="button" class="tone-pill" class:active={aiTone === 'premium'} onclick={() => (aiTone = 'premium')}>Премиум</button>
              </div>
            </div>

            <div class="ai-inputs-stack">
              <div class="field-item">
                <label for="ai-lot-idea">Идея / название товара</label>
                <input
                  id="ai-lot-idea"
                  type="text"
                  class="clean-input"
                  bind:value={aiIdea}
                  placeholder="Например: «Пополнение Steam по логину 24/7» или «Подписчики в Telegram»"
                />
              </div>

              <div class="field-item">
                <div class="ai-label-row">
                  <label for="ai-lot-details">Описание и детали для ИИ (условия, выдача, гарантии)</label>
                  {#if (values['fields[desc][ru]'] || '').trim()}
                    <button
                      type="button"
                      class="ai-fill-chip"
                      onclick={() => {
                        aiDetails = values['fields[desc][ru]'] || '';
                      }}
                    >
                      Взять из текущего описания
                    </button>
                  {/if}
                </div>
                <textarea
                  id="ai-lot-details"
                  class="clean-textarea"
                  rows="3"
                  bind:value={aiDetails}
                  placeholder="Опишите любые подробности: как проходит выдача, что нужно от покупателя, сроки, бонусы, ограничения..."
                ></textarea>
              </div>
            </div>

            <div class="ai-actions-row">
              <button
                type="button"
                class="ai-btn primary"
                disabled={isGeneratingAi}
                onclick={() => handleAiGenerate('full')}
              >
                {#if isGeneratingAi}
                  <Loader2 size={13} class="spin-ico" />
                  <span>Генерация...</span>
                {:else}
                  <Sparkles size={13} />
                  <span>Сгенерировать всё (RU + EN)</span>
                {/if}
              </button>

              <button
                type="button"
                class="ai-btn"
                disabled={isGeneratingAi}
                onclick={() => handleAiGenerate('improve')}
              >
                <Wand2 size={13} />
                <span>Улучшить текущие</span>
              </button>

              <button
                type="button"
                class="ai-btn"
                disabled={isGeneratingAi}
                onclick={() => handleAiGenerate('translate')}
              >
                <Languages size={13} />
                <span>Перевести RU → EN</span>
              </button>
            </div>
          </section>

          <!-- Dynamic Category Fields (Dropdowns, Inputs from FunPay) -->
          {#if visibleCategoryFields.length > 0}
            <section class="editor-section">
              <h4 class="section-heading">Параметры категории</h4>
              <div class="fields-grid">
                {#each visibleCategoryFields as field (field.name)}
                  <div class="field-item" class:full-span={field.field_type === 'textarea'}>
                    {#if field.field_type === 'checkbox'}
                      <div class="toggle-line">
                        <span>{field.label}</span>
                        <Toggle
                          checked={values[field.name] === 'on'}
                          onchange={(chk) => setFieldValue(field.name, chk ? 'on' : '')}
                        />
                      </div>
                    {:else}
                      <label for={`fp-f-${field.name}`}>{field.label}</label>
                      {#if field.field_type === 'select'}
                        <GlassSelect
                          id={`fp-f-${field.name}`}
                          options={field.options}
                          value={values[field.name] ?? ''}
                          onchange={(val) => setFieldValue(field.name, val)}
                        />
                      {:else if field.field_type === 'textarea'}
                        <textarea
                          id={`fp-f-${field.name}`}
                          class="clean-textarea"
                          rows="3"
                          value={values[field.name] ?? ''}
                          placeholder={field.placeholder ?? ''}
                          oninput={(e) => setFieldValue(field.name, e.currentTarget.value)}
                        ></textarea>
                      {:else}
                        <input
                          id={`fp-f-${field.name}`}
                          type="text"
                          class="clean-input"
                          value={values[field.name] ?? ''}
                          placeholder={field.placeholder ?? ''}
                          oninput={(e) => setFieldValue(field.name, e.currentTarget.value)}
                        />
                      {/if}
                    {/if}
                  </div>
                {/each}
              </div>
            </section>
          {/if}

          <!-- RU / EN Texts -->
          {#if hasTextFields || !formFields.length}
            <section class="editor-section">
              <div class="section-head-split">
                <h4 class="section-heading">Тексты и описание</h4>
                <div class="lang-tabs">
                  <button type="button" class:active={activeLangTab === 'ru'} onclick={() => (activeLangTab = 'ru')}>Русский (RU)</button>
                  <button type="button" class:active={activeLangTab === 'en'} onclick={() => (activeLangTab = 'en')}>English (EN)</button>
                </div>
              </div>

              {#if activeLangTab === 'ru'}
                {@const sumRu = getSummaryKey('ru')}
                <div class="text-fields-stack">
                  <div class="field-item">
                    <label for="lot-sum-ru">Краткое описание (RU)</label>
                    <input
                      id="lot-sum-ru"
                      type="text"
                      class="clean-input"
                      value={values[sumRu] ?? ''}
                      oninput={(e) => setFieldValue(sumRu, e.currentTarget.value)}
                      placeholder="Заголовок лота в списке предложений"
                    />
                  </div>
                  <div class="field-item">
                    <label for="lot-desc-ru">Подробное описание (RU)</label>
                    <textarea
                      id="lot-desc-ru"
                      class="clean-textarea"
                      rows="4"
                      value={values['fields[desc][ru]'] ?? ''}
                      oninput={(e) => setFieldValue('fields[desc][ru]', e.currentTarget.value)}
                      placeholder="Условия, скорость выдачи, гарантии..."
                    ></textarea>
                  </div>
                  <div class="field-item">
                    <label for="lot-pay-ru">Сообщение покупателю после оплаты (RU)</label>
                    <textarea
                      id="lot-pay-ru"
                      class="clean-textarea"
                      rows="3"
                      value={values['fields[payment_msg][ru]'] ?? ''}
                      oninput={(e) => setFieldValue('fields[payment_msg][ru]', e.currentTarget.value)}
                      placeholder="Инструкция, которая придёт покупателю сразу после оплаты"
                    ></textarea>
                  </div>
                </div>
              {:else}
                {@const sumEn = getSummaryKey('en')}
                <div class="text-fields-stack">
                  <div class="field-item">
                    <label for="lot-sum-en">Short description (EN)</label>
                    <input
                      id="lot-sum-en"
                      type="text"
                      class="clean-input"
                      value={values[sumEn] ?? ''}
                      oninput={(e) => setFieldValue(sumEn, e.currentTarget.value)}
                      placeholder="Short offer title in English"
                    />
                  </div>
                  <div class="field-item">
                    <label for="lot-desc-en">Detailed description (EN)</label>
                    <textarea
                      id="lot-desc-en"
                      class="clean-textarea"
                      rows="4"
                      value={values['fields[desc][en]'] ?? ''}
                      oninput={(e) => setFieldValue('fields[desc][en]', e.currentTarget.value)}
                      placeholder="Details, delivery speed, rules..."
                    ></textarea>
                  </div>
                  <div class="field-item">
                    <label for="lot-pay-en">Message to buyer after payment (EN)</label>
                    <textarea
                      id="lot-pay-en"
                      class="clean-textarea"
                      rows="3"
                      value={values['fields[payment_msg][en]'] ?? ''}
                      oninput={(e) => setFieldValue('fields[payment_msg][en]', e.currentTarget.value)}
                      placeholder="Post-payment instructions for international buyers"
                    ></textarea>
                  </div>
                </div>
              {/if}
            </section>
          {/if}

          <!-- Price, Amount, Active, Auto Delivery -->
          <section class="editor-section">
            <h4 class="section-heading">Цена, наличие и статус</h4>
            <div class="fields-grid">
              <div class="field-item">
                <label for="lot-price">Цена (базовая на FunPay)</label>
                <input
                  id="lot-price"
                  type="text"
                  class="clean-input"
                  value={values['price'] ?? ''}
                  oninput={(e) => setFieldValue('price', e.currentTarget.value)}
                  placeholder="100.00"
                />
              </div>
              <div class="field-item">
                <label for="lot-amount">Наличие (шт.)</label>
                <input
                  id="lot-amount"
                  type="text"
                  class="clean-input"
                  value={values['amount'] ?? ''}
                  oninput={(e) => setFieldValue('amount', e.currentTarget.value)}
                  placeholder="1"
                />
              </div>
            </div>

            <div class="toggles-pair">
              <div class="toggle-line">
                <span>Активен (показывать на витрине)</span>
                <Toggle
                  checked={values['active'] === 'on'}
                  onchange={(chk) => setFieldValue('active', chk ? 'on' : '')}
                />
              </div>
              {#if 'auto_delivery' in values || formFields.some((f) => f.name === 'auto_delivery')}
                <div class="toggle-line">
                  <span>Автоматическая выдача</span>
                  <Toggle
                    checked={isAutoDeliveryOn}
                    onchange={(chk) => setFieldValue('auto_delivery', chk ? 'on' : '')}
                  />
                </div>
              {/if}
            </div>

            {#if isAutoDeliveryOn || (values['secrets'] ?? '').trim().length > 0}
              <div class="field-item" style="margin-top: 10px;">
                <label for="lot-secrets">Товары для автовыдачи (по 1 на строку)</label>
                <textarea
                  id="lot-secrets"
                  class="clean-textarea mono"
                  rows="4"
                  value={values['secrets'] ?? ''}
                  oninput={(e) => setFieldValue('secrets', e.currentTarget.value)}
                  placeholder="KEY-001&#10;KEY-002"
                ></textarea>
              </div>
            {/if}
          </section>
        {/if}
      </div>

      <!-- Footer -->
      {#if formMeta && !isLoading && !loadError}
        <footer class="lot-modal-foot">
          <div class="foot-left">
            {#if formMeta.offer_id && formMeta.offer_id !== '0' && !isCloneMode}
              {#if !confirmDelete}
                <button type="button" class="danger-ghost-btn" onclick={() => (confirmDelete = true)}>
                  <Trash2 size={13} />
                  <span>Удалить</span>
                </button>
              {:else}
                <button type="button" class="danger-confirm-btn" disabled={isDeleting} onclick={handleDelete}>
                  <span>{isDeleting ? 'Удаление...' : 'Точно удалить?'}</span>
                </button>
                <button type="button" class="cancel-mini-btn" onclick={() => (confirmDelete = false)}>Отмена</button>
              {/if}

              <SecondaryButton size="sm" onclick={handleDuplicateAsNew}>
                <Copy size={13} />
                <span>Как новый лот</span>
              </SecondaryButton>
            {/if}
          </div>

          <div class="foot-right">
            <SecondaryButton size="sm" onclick={() => (open = false)}>Отмена</SecondaryButton>
            <PrimaryButton size="sm" disabled={isSaving} onclick={handleSave}>
              {#if isSaving}
                <Loader2 size={13} class="spin-ico" />
                <span>Сохранение...</span>
              {:else}
                <Save size={13} />
                <span>Сохранить на FunPay</span>
              {/if}
            </PrimaryButton>
          </div>
        </footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .lot-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1120;
    background: var(--bg-backdrop, rgba(0, 0, 0, 0.36));
    backdrop-filter: blur(6px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }

  .lot-modal-sheet {
    width: min(860px, 100%);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    border-radius: 16px;
    background: var(--bg-modal, rgba(22, 24, 30, 0.94));
    border: 1px solid var(--border-subtle);
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.5);
    overflow: hidden;
  }

  :global(:root[data-theme="glass"]) .lot-modal-sheet {
    background: rgba(255, 255, 255, 0.09);
    backdrop-filter: blur(26px) saturate(155%);
    -webkit-backdrop-filter: blur(26px) saturate(155%);
    border-color: rgba(255, 255, 255, 0.16);
  }

  .lot-modal-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 20px 12px;
    border-bottom: 1px solid var(--border-divider);
  }

  .head-badges {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 4px;
  }

  .cat-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 6px;
    background: rgba(59, 130, 246, 0.16);
    color: #93c5fd;
  }

  .mode-badge {
    font-size: 11px;
    font-family: var(--font-mono);
    padding: 2px 8px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    color: var(--text-secondary);
  }

  .mode-badge.new {
    background: rgba(34, 197, 94, 0.16);
    color: #4ade80;
  }

  .head-title {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .icon-pill-btn {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .icon-pill-btn:hover {
    color: var(--text-primary);
    background: rgba(255, 255, 255, 0.11);
  }

  .lot-modal-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 20px 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .center-state,
  .error-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 36px 20px;
    text-align: center;
    color: var(--text-secondary);
    font-size: 13px;
  }

  .ai-lot-card {
    padding: 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.13);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ai-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .ai-title-wrap {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  :global(.ai-spark) {
    color: var(--color-accent);
  }

  .ai-tone-pills {
    display: flex;
    gap: 5px;
  }

  .tone-pill {
    padding: 3px 9px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }

  .tone-pill.active {
    background: rgba(255, 255, 255, 0.12);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .ai-inputs-stack {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ai-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .ai-fill-chip {
    padding: 2px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    transition: background-color 0.14s ease, color 0.14s ease;
  }

  .ai-fill-chip:hover {
    background: rgba(255, 255, 255, 0.11);
    color: var(--text-primary);
  }

  .ai-actions-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .ai-btn {
    height: 30px;
    padding: 0 11px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }

  .ai-btn.primary {
    background: var(--color-accent);
    border-color: transparent;
    color: #fff;
  }

  .ai-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .editor-section {
    padding: 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--border-divider);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .section-heading {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .section-head-split {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .lang-tabs {
    display: flex;
    gap: 4px;
    background: rgba(0, 0, 0, 0.22);
    padding: 3px;
    border-radius: 8px;
  }

  .lang-tabs button {
    padding: 4px 10px;
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 11.5px;
    cursor: pointer;
  }

  .lang-tabs button.active {
    background: rgba(255, 255, 255, 0.14);
    color: var(--text-primary);
    font-weight: 600;
  }

  .fields-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 10px;
  }

  .text-fields-stack {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .field-item {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .field-item.full-span {
    grid-column: 1 / -1;
  }

  .field-item label {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .clean-input,
  .clean-textarea {
    width: 100%;
    padding: 8px 10px;
    border-radius: 9px;
    border: 1px solid var(--border-divider);
    background: var(--bg-input, rgba(255, 255, 255, 0.055));
    color: var(--text-primary);
    font-size: 13px;
    font-family: inherit;
    box-sizing: border-box;
    transition: border-color 0.16s ease, box-shadow 0.16s ease, background-color 0.16s ease;
  }

  .clean-input:focus,
  .clean-textarea:focus {
    outline: none;
    border-color: var(--color-accent-border, rgba(0, 113, 227, 0.45));
    box-shadow: 0 0 0 3px var(--color-accent-subtle, rgba(0, 113, 227, 0.14));
  }

  .clean-textarea {
    resize: vertical;
    min-height: 64px;
  }

  .clean-textarea.mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }

  .toggles-pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .toggle-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-divider);
    font-size: 12.5px;
    color: var(--text-primary);
  }

  .lot-modal-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 20px;
    border-top: 1px solid var(--border-divider);
    background: rgba(0, 0, 0, 0.14);
  }

  .foot-left,
  .foot-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .danger-ghost-btn,
  .danger-confirm-btn,
  .cancel-mini-btn {
    height: 32px;
    padding: 0 11px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }

  .danger-ghost-btn {
    border: 1px solid rgba(239, 68, 68, 0.3);
    background: rgba(239, 68, 68, 0.08);
    color: #f87171;
  }

  .danger-confirm-btn {
    border: none;
    background: #ef4444;
    color: #fff;
  }

  .cancel-mini-btn {
    border: 1px solid var(--border-divider);
    background: transparent;
    color: var(--text-secondary);
  }

  :global(.spin-ico) {
    animation: lotSpin 0.9s linear infinite;
  }

  @keyframes lotSpin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
