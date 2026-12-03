import { marked } from 'marked';
import DOMPurify from 'dompurify';

// Configure marked with GitHub-Flavored Markdown and automatic line breaks
marked.setOptions({
  gfm: true,
  breaks: true,
});

const ALLOWED_TAGS = [
  'p',
  'br',
  'strong',
  'b',
  'em',
  'i',
  'u',
  's',
  'del',
  'code',
  'pre',
  'blockquote',
  'ul',
  'ol',
  'li',
  'a',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'hr',
  'table',
  'thead',
  'tbody',
  'tr',
  'th',
  'td',
  'span',
];

const ALLOWED_ATTR = ['href', 'target', 'rel', 'class'];

let hookRegistered = false;
function ensurePurifyHook() {
  if (hookRegistered || typeof window === 'undefined') return;
  DOMPurify.addHook('afterSanitizeAttributes', (node) => {
    if (node.tagName === 'A') {
      const href = node.getAttribute('href') || '';
      if (!/^(?:https?:|mailto:|#)/i.test(href.trim())) {
        node.removeAttribute('href');
      }
      node.setAttribute('target', '_blank');
      node.setAttribute('rel', 'noopener noreferrer');
      node.classList.add('chat-link');
    }
  });
  hookRegistered = true;
}

/**
 * Safely parse markdown content with full line-break preservation and strict DOMPurify XSS sanitization.
 */
export function renderMarkdown(content: string | undefined | null): string {
  if (!content) return '';
  const str = String(content);

  try {
    ensurePurifyHook();
    const rawHtml = marked.parse(str) as string;
    return DOMPurify.sanitize(rawHtml, {
      ALLOWED_TAGS,
      ALLOWED_ATTR,
      ALLOW_DATA_ATTR: false,
      ALLOWED_URI_REGEXP: /^(?:https?:|mailto:|#)/i,
    });
  } catch {
    return str
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/\n/g, '<br/>');
  }
}
