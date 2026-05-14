import { readdirSync, statSync, existsSync } from 'fs';
import { join, relative, resolve } from 'path';

// WARN: synchronous filesystem I/O — acceptable at startup, not per-request
export class Router {
  constructor(routesDir) {
    this.routesDir = resolve(routesDir);
    this.routes = [];
    this._scan(this.routesDir, '');
  }

  _scan(dir, prefix) {
    let entries;
    try { entries = readdirSync(dir); }
    catch { return; }

    for (const name of entries) {
      const full = join(dir, name);
      const st = statSync(full);
      if (st.isDirectory()) {
        const seg = name.startsWith('[') && name.endsWith(']')
          ? `:${name.slice(1, -1)}`
          : name;
        this._scan(full, `${prefix}/${seg}`);
      } else if (st.isFile()) {
        this._addRoute(prefix, name, full);
      }
    }
  }

  _addRoute(prefix, filename, fullPath) {
    const base = filename.replace(/\.(fl|jsx|tsx|js|ts)$/, '');
    // route files: +page, +layout, +error, +page.server, +handler
    const kind = base.replace(/^\+/, '');
    const routePath = prefix || '/';

    this.routes.push({
      kind,          // 'page' | 'layout' | 'error' | 'page.server' | 'handler'
      path: routePath,
      file: fullPath,
      params: this._extractParams(prefix),
    });
  }

  _extractParams(prefix) {
    const params = [];
    for (const seg of prefix.split('/')) {
      if (seg.startsWith(':')) params.push(seg.slice(1));
    }
    return params;
  }

  match(url) {
    const parsed = new URL(url, 'http://localhost');
    const segments = parsed.pathname.split('/').filter(Boolean);

    for (const route of this.routes) {
      if (route.kind !== 'page') continue;
      const routeSegs = route.path.split('/').filter(Boolean);
      if (routeSegs.length !== segments.length) continue;

      const params = {};
      let match = true;
      for (let i = 0; i < routeSegs.length; i++) {
        if (routeSegs[i].startsWith(':')) {
          params[routeSegs[i].slice(1)] = segments[i];
        } else if (routeSegs[i] !== segments[i]) {
          match = false;
          break;
        }
      }
      if (match) return { route, params, remaining: '' };
    }
    return null;
  }

  // HACK: dynamic import of route files — works with Vite's SSR transform
  async loadPage(pathname) {
    const match = this.match(pathname);
    if (!match) return null;
    const mod = await import(match.route.file);
    return { component: mod.default || mod.Component, params: match.params, route: match.route };
  }
}
