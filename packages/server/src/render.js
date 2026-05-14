import { renderComponent } from '@flare/runtime';

// SAFETY: renderToString calls Component() which may have side effects (effects)
// Effects are client-only and short-circuit in SSR via the ssr.js h() implementation.

export async function renderPage(Component, props = {}) {
  try {
    const vnodes = Component(props);
    return renderComponent(() => vnodes, {});
  } catch (err) {
    return `<div data-flare-error>${escapeHtml(err.message)}</div>`;
  }
}

export function renderLayout(Component, content) {
  const vnodes = Component({ children: content });
  return renderComponent(() => vnodes, {});
}

export function htmlDocument(body, opts = {}) {
  const { title = 'Flare App', lang = 'en', head = '' } = opts;
  return `<!DOCTYPE html>
<html lang="${lang}">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>${escapeHtml(title)}</title>
${head}
</head>
<body>
<div id="app">${body}</div>
</body>
</html>`;
}

function escapeHtml(str) {
  return String(str).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}
