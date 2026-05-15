import { readdirSync, statSync } from 'fs';
import { join, resolve } from 'path';

export class Router {
  constructor(routesDir) {
    this.routesDir = resolve(routesDir);
    this.routes = [];
    this._scan(this.routesDir, '');
  }

  _scan(dir, prefix) {
    let entries;
    try { entries = readdirSync(dir); } catch { return; }
    for (const name of entries) {
      const full = join(dir, name);
      const st = statSync(full);
      if (st.isDirectory()) {
        const seg = name.startsWith('[') && name.endsWith(']')
          ? `:${name.slice(1, -1)}` : name;
        this._scan(full, `${prefix}/${seg}`);
      } else if (st.isFile()) {
        const base = name.replace(/\.(fl|jsx|tsx|js|ts)$/, '');
        const kind = base.replace(/^\+/, '');
        this.routes.push({ kind, path: prefix || '/', file: full, params: this._extractParams(prefix) });
      }
    }
  }

  _extractParams(prefix) {
    const params = [];
    for (const seg of prefix.split('/')) {
      if (seg.startsWith(':')) params.push(seg.slice(1));
    }
    return params;
  }

  _matchUrl(pathname) {
    const segments = pathname.split('/').filter(Boolean);
    for (const route of this.routes) {
      if (route.kind !== 'page') continue;
      const routeSegs = route.path.split('/').filter(Boolean);
      if (routeSegs.length !== segments.length) continue;
      const params = {};
      let match = true;
      for (let i = 0; i < routeSegs.length; i++) {
        if (routeSegs[i].startsWith(':')) {
          params[routeSegs[i].slice(1)] = segments[i];
        } else if (routeSegs[i] !== segments[i]) { match = false; break; }
      }
      if (match) return params;
    }
    return null;
  }

  // HACK: dynamic import of route files — works with Vite's SSR transform
  async loadPage(pathname) {
    const segments = pathname.split('/').filter(Boolean);
    for (const route of this.routes) {
      if (route.kind !== 'page') continue;
      const routeSegs = route.path.split('/').filter(Boolean);
      if (routeSegs.length !== segments.length) continue;
      const params = {};
      let match = true;
      for (let i = 0; i < routeSegs.length; i++) {
        if (routeSegs[i].startsWith(':')) { params[routeSegs[i].slice(1)] = segments[i]; }
        else if (routeSegs[i] !== segments[i]) { match = false; break; }
      }
      if (!match) continue;
      const mod = await import(route.file);
      return { component: mod.default || mod.Component, params, route };
    }
    return null;
  }

  async loadServerModule(pathname) {
    const segments = pathname.split('/').filter(Boolean);
    for (const route of this.routes) {
      if (route.kind !== 'page.server') continue;
      const routeSegs = route.path.split('/').filter(Boolean);
      if (routeSegs.length !== segments.length) continue;
      const params = {};
      let match = true;
      for (let i = 0; i < routeSegs.length; i++) {
        if (routeSegs[i].startsWith(':')) { params[routeSegs[i].slice(1)] = segments[i]; }
        else if (routeSegs[i] !== segments[i]) { match = false; break; }
      }
      if (!match) continue;
      const mod = await import(route.file);
      return {
        load: mod.load || null,
        actions: mod.actions || null,
        params,
      };
    }
    return null;
  }
}
