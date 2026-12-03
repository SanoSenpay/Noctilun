import { test } from 'node:test';
import assert from 'node:assert/strict';
import { renderMarkdown } from './markdown';

test('renderMarkdown: formats bold, code, and lists with line breaks', () => {
  const input = `Ку! 👋 Приветствую!
1. **Разбор сделок:** Нужен ли анализ?
2. **Безопасность:** Проверка настроек \`quickjs\`.`;

  const output = renderMarkdown(input);

  assert.ok(output.includes('<strong>Разбор сделок:</strong>'));
  assert.ok(output.includes('<strong>Безопасность:</strong>'));
  assert.ok(output.includes('<code>quickjs</code>'));
  assert.ok(output.includes('Ку! 👋 Приветствую!'));
});

test('renderMarkdown: sanitizes scripts and formats external links', () => {
  const input = `Посетите [FunPay](https://funpay.com) <script>alert(1)</script>`;
  const output = renderMarkdown(input);

  assert.ok(!output.includes('<script>'));
  assert.ok(output.includes('target="_blank"'));
  assert.ok(output.includes('class="chat-link"'));
  assert.ok(output.includes('href="https://funpay.com"'));
});

test('renderMarkdown: handles empty and null inputs safely', () => {
  assert.equal(renderMarkdown(''), '');
  assert.equal(renderMarkdown(null as any), '');
  assert.equal(renderMarkdown(undefined as any), '');
});
