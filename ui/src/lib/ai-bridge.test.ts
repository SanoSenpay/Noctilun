import { test } from 'node:test';
import assert from 'node:assert/strict';
import { AiBridge, AiBridgeError } from './ai-bridge';

test('AiBridge: rejects empty prompt', async () => {
  const bridge = new AiBridge();
  await assert.rejects(
    async () => {
      await bridge.queryAgent({ prompt: '   ' });
    },
    (err: any) => {
      assert(err instanceof AiBridgeError);
      assert.strictEqual(err.code, 'EMPTY_PROMPT');
      return true;
    }
  );
});

test('AiBridge: handles connection refused for LM Studio with fallback diagnostic', async () => {
  const bridge = new AiBridge();
  const mockFetch = async () => {
    throw new Error('fetch failed: connect ECONNREFUSED 127.0.0.1:1234');
  };

  const res = await bridge.queryAgent({
    prompt: 'Как настроить автовыдачу?',
    provider: 'lm-studio',
    endpoint: 'http://localhost:1234/v1',
    fetchFn: mockFetch as any,
  });

  assert.strictEqual(res.isFallback, true);
  assert(res.thinking?.includes('LM Studio'));
  assert(res.durationMs >= 0);
  assert(res.text.length > 0);
});

test('AiBridge: queries OpenAI-compatible endpoint (LM Studio / Bionic) successfully', async () => {
  const bridge = new AiBridge();
  const mockFetch = async (url: any, opts: any) => {
    assert(String(url).endsWith('/chat/completions'));
    const body = JSON.parse(opts.body);
    assert.strictEqual(body.model, 'qwen2.5-coder-7b');
    return {
      ok: true,
      status: 200,
      statusText: 'OK',
      json: async () => ({
        choices: [
          {
            message: {
              role: 'assistant',
              content: '<think>Генерация плагина QuickJS</think>Плагин готов к работе!',
            },
          },
        ],
      }),
    };
  };

  const res = await bridge.queryAgent({
    prompt: 'Создай плагин',
    provider: 'lm-studio',
    endpoint: 'http://localhost:1234/v1',
    model: 'qwen2.5-coder-7b',
    fetchFn: mockFetch as any,
  });

  assert.strictEqual(res.isFallback, false);
  assert.strictEqual(res.thinking, 'Генерация плагина QuickJS');
  assert.strictEqual(res.text, 'Плагин готов к работе!');
  assert.strictEqual(res.modelUsed, 'qwen2.5-coder-7b');
  assert.strictEqual(res.provider, 'lm-studio');
});

test('AiBridge: tests connection and counts models', async () => {
  const bridge = new AiBridge();
  const mockFetch = async () => ({
    ok: true,
    status: 200,
    statusText: 'OK',
    json: async () => ({
      data: [
        { id: 'deepseek-r1-distill-qwen-8b' },
        { id: 'meta-llama-3.1-8b-instruct' },
      ],
    }),
  });

  const res = await bridge.testConnection('lm-studio', 'http://localhost:1234/v1', mockFetch as any);
  assert.strictEqual(res.ok, true);
  assert.strictEqual(res.modelCount, 2);
  assert(res.latencyMs >= 0);
});

test('AiBridge: handles timeout with AbortError correctly', async () => {
  const bridge = new AiBridge();
  const mockFetch = async (_url: any, opts: any) => {
    return new Promise((_resolve, reject) => {
      opts.signal.addEventListener('abort', () => {
        const err = new Error('The operation was aborted');
        err.name = 'AbortError';
        reject(err);
      });
    });
  };

  await assert.rejects(
    async () => {
      await bridge.queryAgent({
        prompt: 'Сложный запрос',
        timeoutMs: 50,
        fetchFn: mockFetch as any,
      });
    },
    (err: any) => {
      assert(err instanceof AiBridgeError);
      assert.strictEqual(err.code, 'TIMEOUT');
      return true;
    }
  );
});

test('AiBridge: handles 404 model not found error', async () => {
  const bridge = new AiBridge();
  const mockFetch = async () => ({
    ok: false,
    status: 404,
    statusText: 'Not Found',
  });

  await assert.rejects(
    async () => {
      await bridge.queryAgent({
        prompt: 'Привет',
        model: 'missing-model-xyz',
        fetchFn: mockFetch as any,
      });
    },
    (err: any) => {
      assert(err instanceof AiBridgeError);
      assert.strictEqual(err.code, 'MODEL_NOT_FOUND');
      assert.strictEqual(err.status, 404);
      return true;
    }
  );
});
