import { invoke } from '@tauri-apps/api/core';
import { aiBridge } from './ai-bridge';

export interface FunPayLotRecord {
  id: string;
  category: string;
  node_id?: string | null;
  title: string;
  price_text: string;
  amount_text?: string | null;
  url: string;
}

export interface FunPayLotFieldOption {
  value: string;
  label: string;
}

export interface FunPayLotFieldCondition {
  id: string;
  list: string[];
}

export interface FunPayLotFormField {
  name: string;
  label: string;
  field_type: 'text' | 'textarea' | 'number' | 'select' | 'checkbox' | 'hidden';
  value: string;
  placeholder?: string | null;
  options: FunPayLotFieldOption[];
  required: boolean;
  field_id?: string | null;
  conditions?: FunPayLotFieldCondition[];
}

export interface FunPayLotEditForm {
  offer_id: string;
  node_id: string;
  category_name: string;
  csrf_token: string;
  form_created_at: string;
  raw_fields: Record<string, string>;
  fields: FunPayLotFormField[];
}

export interface FunPayLotSaveResult {
  ok: boolean;
  offer_id?: string | null;
  url?: string | null;
  message?: string | null;
}

export interface GeneratedLotCopy {
  summary_ru?: string;
  summary_en?: string;
  desc_ru?: string;
  desc_en?: string;
  payment_msg_ru?: string;
  payment_msg_en?: string;
}

export async function fetchLotEditForm(params: {
  offerId?: string | null;
  nodeId?: string | null;
}): Promise<FunPayLotEditForm> {
  return await invoke<FunPayLotEditForm>('get_lot_edit_form', {
    offerId: params.offerId || null,
    nodeId: params.nodeId || null,
  });
}

export async function saveLotForm(
  fields: Record<string, string>
): Promise<FunPayLotSaveResult> {
  return await invoke<FunPayLotSaveResult>('save_lot_form', { fields });
}

export async function deleteFunPayLot(offerId: string): Promise<void> {
  await invoke('delete_lot', { offerId });
}

function extractJsonObject(raw: string): Record<string, unknown> {
  const cleaned = raw
    .replace(/```json\s*/gi, '')
    .replace(/```\s*/g, '')
    .trim();

  const start = cleaned.indexOf('{');
  const end = cleaned.lastIndexOf('}');
  if (start === -1 || end <= start) {
    throw new Error('ИИ не вернул JSON со структурой полей лота');
  }
  const slice = cleaned.slice(start, end + 1);
  return JSON.parse(slice);
}

export async function generateLotWithAi(params: {
  idea: string;
  details?: string;
  categoryName: string;
  mode: 'full' | 'improve' | 'translate';
  tone: 'sales' | 'concise' | 'premium';
  currentValues: {
    summary_ru: string;
    summary_en: string;
    desc_ru: string;
    desc_en: string;
    payment_msg_ru: string;
    payment_msg_en: string;
  };
}): Promise<GeneratedLotCopy> {
  const cfg = aiBridge.getConfig();
  const toneDesc =
    params.tone === 'concise'
      ? 'максимально кратко, структурно и без воды'
      : params.tone === 'premium'
      ? 'в стиле премиального сервиса с акцентом на надёжность и гарантию'
      : 'продающе, живо, но без спама капсом и лишних эмодзи';

  const taskInstruction =
    params.mode === 'translate'
      ? `Переведи существующие русские поля лота на естественный английский язык для покупателей FunPay.`
      : params.mode === 'improve'
      ? `Улучши существующие тексты лота (${toneDesc}), сохрани смысл, сделай понятными условия покупки и заполни недостающие RU/EN поля.`
      : `Создай полный продающий лот на FunPay по идее и описанию владельца (${toneDesc}) сразу на русском (RU) и английском (EN).`;

  const prompt = [
    `Категория FunPay: ${params.categoryName || 'Общая'}`,
    `Задача: ${taskInstruction}`,
    params.idea.trim() ? `Название / краткая идея товара: ${params.idea.trim()}` : '',
    params.details?.trim()
      ? `Подробное описание, условия, требования и детали от владельца (обязательно учти это в описании и сообщении после оплаты):\n${params.details.trim()}`
      : '',
    `Текущие значения полей:\n${JSON.stringify(params.currentValues, null, 2)}`,
    `Верни ТОЛЬКО валидный JSON-объект (без пояснений вокруг) с ключами:\n{\n  "summary_ru": "краткое название до 100 символов",\n  "summary_en": "short English title up to 100 chars",\n  "desc_ru": "подробное описание на русском (что входит, как проходит выдача, условия)",\n  "desc_en": "detailed description in English",\n  "payment_msg_ru": "сообщение покупателю сразу после оплаты (что написать/сделать для получения)",\n  "payment_msg_en": "post-payment message to buyer in English"\n}`,
  ]
    .filter(Boolean)
    .join('\n\n');

  const res = await aiBridge.queryAgent({
    prompt,
    model: cfg.model,
    provider: cfg.provider,
    endpoint: cfg.endpoint,
    dialect: cfg.dialect,
    temperature: params.mode === 'translate' ? 0.2 : 0.65,
    systemPrompt:
      'Ты — помощник продавца на FunPay. Отвечай строго одним JSON-объектом с полями summary_ru, summary_en, desc_ru, desc_en, payment_msg_ru, payment_msg_en. Не выдумывай фейковые скидки, соблюдай правила площадки.',
    enableMcpTools: false,
    timeoutMs: 45000,
  });

  if (res.isFallback || res.error) {
    throw new Error(res.error || 'Подключённый ИИ-агент недоступен. Проверьте «Настройки».');
  }

  const parsed = extractJsonObject(res.text);
  const str = (k: string) =>
    typeof parsed[k] === 'string' ? (parsed[k] as string).trim() : undefined;

  if (params.mode === 'translate') {
    return {
      summary_en: str('summary_en'),
      desc_en: str('desc_en'),
      payment_msg_en: str('payment_msg_en'),
    };
  }

  return {
    summary_ru: str('summary_ru'),
    summary_en: str('summary_en'),
    desc_ru: str('desc_ru'),
    desc_en: str('desc_en'),
    payment_msg_ru: str('payment_msg_ru'),
    payment_msg_en: str('payment_msg_en'),
  };
}
