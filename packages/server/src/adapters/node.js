import { createServer as createHttpServer } from 'http';
import { readFileSync, existsSync } from 'fs';
import { extname, join } from 'path';
import { Router } from '../router.js';
import { renderPage, htmlDocument } from '../render.js';

const MIME = {
  '.html': 'text/html',
  '.js': 'application/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.svg': 'image/svg+xml',
};

export function createServer(opts = {}) {
  const { port = 3000, routesDir = 'src/routes', publicDir = 'public', dev = false } = opts;
  const router = new Router(routesDir);

  const server = createHttpServer(async (req, res) => {
    try {
      const url = new URL(req.url, 'http://localhost');
      const pathname = url.pathname;

      // WARN: static files served synchronously — use a CDN in production
      if (!dev) {
        const staticFile = join(publicDir, pathname === '/' ? '/index.html' : pathname);
        if (existsSync(staticFile) && !staticFile.includes('..')) {
          const ext = extname(staticFile);
          res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
          res.end(readFileSync(staticFile));
          return;
        }
      }

      const page = await router.loadPage(pathname);
      if (!page) {
        res.writeHead(404, { 'Content-Type': 'text/html' });
        res.end(htmlDocument('<h1>404 Not Found</h1>', { title: '404' }));
        return;
      }

      const body = await renderPage(page.component, page.params);
      res.writeHead(200, { 'Content-Type': 'text/html' });
      res.end(htmlDocument(body, { title: pathname }));
    } catch (err) {
      console.error('Flare server error:', err);
      res.writeHead(500, { 'Content-Type': 'text/html' });
      res.end(htmlDocument('<h1>500 Server Error</h1>', { title: 'Error' }));
    }
  });

  server.listen(port, () => {
    console.log(`Flare server running on http://localhost:${port}`);
  });

  return server;
}
