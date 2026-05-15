export { $if, $each } from './signals.js';

function escapeHtml(str) {
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

export function h(tag, attrs, children) {
  let html = `<${tag}`;
  if (attrs) {
    for (const [key, val] of Object.entries(attrs)) {
      if (key.startsWith('on')) continue;
      if (typeof val === 'boolean') {
        if (val) html += ` ${key}`;
      } else if (val != null) {
        html += ` ${key}="${escapeHtml(String(val))}"`;
      }
    }
  }
  if (children && children.length > 0) {
    html += '>';
    for (const child of children) {
      html += emitNode(child);
    }
    html += `</${tag}>`;
  } else {
    html += ' />';
  }
  return { __html: html, tag };
}

export function text(value) {
  return escapeHtml(String(value));
}

export function renderComponent(fn, props) {
  const result = fn(props || {});
  if (Array.isArray(result)) {
    return result.map(emitNode).join('');
  }
  return emitNode(result);
}

function emitNode(node) {
  if (node == null) return '';
  if (typeof node === 'string' || typeof node === 'number') return escapeHtml(node);
  if (typeof node === 'function') {
    const val = node()
    if (Array.isArray(val)) return val.map(emitNode).join('')
    return escapeHtml(String(val))
  }
  if (node.__html) return node.__html;
  if (node instanceof Array) return node.map(emitNode).join('');
  return String(node);
}
