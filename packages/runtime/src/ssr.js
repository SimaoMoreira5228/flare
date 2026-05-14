import { signal, derived, effect } from './signals.js';

export { signal, derived, effect };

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
      if (child == null) continue;
      if (typeof child === 'string' || typeof child === 'number') {
        html += escapeHtml(child);
      } else if (typeof child === 'function') {
        try { html += escapeHtml(String(child())); } catch { html += ''; }
      } else if (typeof child === 'object' && child.__html) {
        html += child.__html;
      } else if (typeof child === 'string') {
        html += child;
      }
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
  if (typeof node === 'function') { try { return escapeHtml(String(node())); } catch { return ''; } }
  if (node.__html) return node.__html;
  if (node instanceof Array) return node.map(emitNode).join('');
  return String(node);
}
