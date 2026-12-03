import { marked } from 'marked';

// Configure marked with GitHub-Flavored Markdown and automatic line breaks
marked.setOptions({
  gfm: true,
  breaks: true,
});

/**
 * Safely parse markdown content with full line-break preservation and XSS sanitization.
 */
export function renderMarkdown(content: string | undefined | null): string {
  if (!content) return '';
  const str = String(content);

  try {
    // 1. Strip dangerous executable script and iframe tags
    const safeSource = str
      .replace(/<script\b[^<]*(?:(?!<\/script>)<[^<]*)*<\/script>/gi, '')
      .replace(/<iframe\b[^<]*(?:(?!<\/iframe>)<[^<]*)*<\/iframe>/gi, '');

    // 2. Parse Markdown through marked (synchronous when no async extensions used)
    let parsed = marked.parse(safeSource) as string;

    // 3. Ensure all links have target="_blank" and rel="noopener noreferrer" for safety
    parsed = parsed.replace(
      /<a\s+(?:[^>]*?\s+)?href="([^"]*)"([^>]*)>/gi,
      '<a href="$1" target="_blank" rel="noopener noreferrer" class="chat-link"$2>'
    );

    return parsed;
  } catch {
    // Graceful fallback: basic HTML escape + newline preservation
    return str
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/\n/g, '<br/>');
  }
}
