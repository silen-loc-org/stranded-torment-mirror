// Minimal static file server for the game, using Bun's built-in HTTP server.

import { readdir } from 'node:fs/promises';
import { extname, join, relative, resolve, sep } from 'node:path';

const rootArgument = process.argv[2];
const root = rootArgument ? resolve(rootArgument) : resolve(import.meta.dir, '..');
const hostname = process.env.HOST ?? '127.0.0.1';
const port = Number(process.env.PORT ?? 8080);

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.glb': 'model/gltf-binary',
  '.gltf': 'model/gltf+json',
  '.bin': 'application/octet-stream',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
};

// Every model under assets/ in a stable order, relative to the served root.
// The model gallery page uses this instead of keeping a manifest in sync.
async function listModels(directory) {
  const entries = await readdir(directory, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...(await listModels(path)));
    else if (/\.(glb|gltf)$/i.test(entry.name)) files.push(relative(root, path));
  }
  return files.sort((a, b) => a.localeCompare(b));
}

const server = Bun.serve({
  hostname,
  port,
  async fetch(request) {
    if (request.method !== 'GET' && request.method !== 'HEAD') {
      return new Response('Method not allowed', { status: 405 });
    }

    const url = new URL(request.url);

    if (url.pathname === '/__models') {
      try {
        return Response.json({ models: await listModels(join(root, 'assets')) });
      } catch {
        return Response.json({ models: [] });
      }
    }

    let pathname;
    try {
      pathname = decodeURIComponent(url.pathname);
    } catch {
      return new Response('Bad request', { status: 400 });
    }

    if (pathname.endsWith('/')) pathname += 'index.html';
    const filePath = resolve(root, `.${pathname}`);
    if (filePath !== root && !filePath.startsWith(root + sep)) {
      return new Response('Forbidden', { status: 403 });
    }

    const file = Bun.file(filePath);
    if (!(await file.exists())) {
      return new Response('Not found', { status: 404 });
    }

    return new Response(request.method === 'HEAD' ? null : file, {
      headers: {
        'Content-Type': MIME[extname(filePath).toLowerCase()] ?? 'application/octet-stream',
      },
    });
  },
});

console.log(`Torment is running at ${server.url}`);
