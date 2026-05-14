export { createServer } from './adapters/node.js';
export { Router } from './router.js';
export { renderPage, renderLayout, htmlDocument } from './render.js';
// HACK: re-export SSR runtime for convenience
export { h, signal, derived, effect, renderComponent } from '@flare/runtime';
