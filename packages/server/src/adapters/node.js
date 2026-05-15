import { createServer as createHttpServer } from 'http';
import { readFileSync, existsSync } from 'fs';
import { extname, join } from 'path';
import { Router } from '../router.js';
import { renderPage, htmlDocument } from '../render.js';

const MIME = {
  '.html': 'text/html', '.js': 'application/javascript', '.css': 'text/css',
  '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg', '.svg': 'image/svg+xml',
};

export function createServer(opts = {}) {
  const { port = 3000, routesDir = 'src/routes', publicDir = 'public', dev = false } = opts;
  const router = new Router(routesDir);

  const server = createHttpServer(async (req, res) => {
    try {
      const url = new URL(req.url, 'http://localhost');
      const pathname = url.pathname;

      if (!dev && req.method === 'GET') {
        const staticFile = join(publicDir, pathname === '/' ? '/index.html' : pathname);
        if (existsSync(staticFile) && !staticFile.includes('..')) {
          const ext = extname(staticFile);
          res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
          res.end(readFileSync(staticFile));
          return;
        }
      }

      if (req.method === 'POST') {
        const serverMod = await router.loadServerModule(pathname);
        if (serverMod && serverMod.actions) {
          const actionName = url.searchParams.get('action') || Object.keys(serverMod.actions)[0];
          const action = serverMod.actions[actionName];
          if (typeof action === 'function') {
            const body = await parseBody(req);
            const result = await action({ request: req, params: serverMod.params, body });
            if (result?.redirect) {
              res.writeHead(302, { Location: result.redirect });
              res.end(); return;
            }
            res.writeHead(200, { 'Content-Type': 'application/json' });
            res.end(JSON.stringify(result || {}));
            return;
          }
        }
      }

      if (req.method === 'GET') {
        const page = await router.loadPage(pathname);
        if (!page) {
          res.writeHead(404, { 'Content-Type': 'text/html' });
          res.end(`<!DOCTYPE html><html><body><h1>404 Not Found</h1></body></html>`);
          return;
        }

        let props = { ...page.params };
        const serverMod = await router.loadServerModule(pathname);
        if (serverMod?.load) {
          const data = await serverMod.load({ params: serverMod.params });
          if (data) props = { ...props, ...data };
        }

        res.writeHead(200, {
          'Content-Type': 'text/html',
          'Transfer-Encoding': 'chunked',
        });
        const bodyStream = renderPage(page.component, props);
        const docStream = htmlDocument(bodyStream);
        const reader = docStream.getReader();
        while (true) {
          const { done, value } = await reader.read();
          if (done) break;
          res.write(value);
        }
        res.end();
        return;
      }

      res.writeHead(405, { 'Content-Type': 'text/plain' });
      res.end('Method Not Allowed');
    } catch (err) {
      console.error('Flare server error:', err);
      res.writeHead(500, { 'Content-Type': 'text/html' });
      res.end('<h1>500 Server Error</h1>');
    }
  });

  server.listen(port, () => { console.log(`Flare server running on http://localhost:${port}`); });
  return server;
}

function parseBody(req) {
  return new Promise((resolve, reject) => {
    let data = '';
    req.on('data', chunk => { data += chunk; });
    req.on('end', () => {
      try {
        const ct = req.headers['content-type'] || '';
        if (ct.includes('application/json')) resolve(JSON.parse(data));
        else if (ct.includes('application/x-www-form-urlencoded')) {
          const params = new URLSearchParams(data);
          const obj = {};
          for (const [k, v] of params) obj[k] = v;
          resolve(obj);
        } else resolve(data);
      } catch { resolve(data); }
    });
    req.on('error', reject);
  });
}
