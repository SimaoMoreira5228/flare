export { signal, derived, effect, batch } from './signals.js';

// HACK: import both, bundlers tree-shake the unused one
import * as _dom from './dom.js';
import * as _ssr from './ssr.js';

const isServer = typeof document === 'undefined';
const mod = isServer ? _ssr : _dom;
export const h = mod.h;
export const text = mod.text;
export const mount = mod.mount;
export const hydrate = mod.hydrate;
export const renderComponent = mod.renderComponent;
