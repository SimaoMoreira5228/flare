import { signal, derived, effect } from './signals.js';

export { signal, derived, effect };

export function h(tag, attrs, children) {
  const el = document.createElement(tag);
  if (attrs) {
    for (const [key, val] of Object.entries(attrs)) {
      if (key.startsWith('on') && typeof val === 'function') {
        el.addEventListener(key.slice(2).toLowerCase(), val);
      } else if (key === 'className' || key === 'class') {
        el.className = val;
      } else if (key === 'style' && typeof val === 'object') {
        Object.assign(el.style, val);
      } else if (typeof val === 'boolean') {
        if (val) el.setAttribute(key, '');
      } else if (val != null) {
        el.setAttribute(key, String(val));
      }
    }
  }
  if (children) {
    for (const child of children) {
      if (child == null) continue;
      if (typeof child === 'string' || typeof child === 'number') {
        el.appendChild(document.createTextNode(String(child)));
      } else if (child instanceof Node) {
        el.appendChild(child);
      } else if (Array.isArray(child)) {
        for (const c of child.flat()) {
          if (c instanceof Node) el.appendChild(c);
        }
      }
    }
  }
  return el;
}

export function text(value) {
  return document.createTextNode(String(value));
}

export function mount(Component, target) {
  const result = Component();
  const parent = typeof target === 'string' ? document.querySelector(target) : target;
  if (!parent) throw new Error(`Flare mount target not found: ${target}`);
  if (Array.isArray(result)) {
    for (const child of result) { if (child instanceof Node) parent.appendChild(child); }
  } else if (result instanceof Node) {
    parent.appendChild(result);
  }
  return () => { parent.innerHTML = ''; };
}

export function renderComponent() { throw new Error('renderComponent is server-only'); }

export function hydrate(Component, opts) {
  const { client, props } = opts || {};
  const trigger = (fn) => {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => fn());
    } else { fn(); }
  };
  const mountFn = () => {
    const container = document.createElement('span');
    const vnode = Component(props || {});
    if (Array.isArray(vnode)) {
      for (const child of vnode) {
        if (child instanceof Node) container.appendChild(child);
      }
    } else if (vnode instanceof Node) {
      container.appendChild(vnode);
    }
    return container;
  };
  switch (client) {
    case 'load': trigger(mountFn); break;
    case 'visible':
      if (typeof IntersectionObserver !== 'undefined') {
        const observer = new IntersectionObserver((entries) => {
          for (const entry of entries) {
            if (entry.isIntersecting) { observer.disconnect(); mountFn(); }
          }
        });
      } else { mountFn(); }
      break;
    case 'idle':
      if (typeof requestIdleCallback !== 'undefined') { requestIdleCallback(mountFn); }
      else { setTimeout(mountFn, 200); }
      break;
    default: mountFn();
  }
}
