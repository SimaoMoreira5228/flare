#!/usr/bin/env node
import { existsSync, mkdirSync, writeFileSync, cpSync } from 'fs'
import { resolve, join } from 'path'
import { execSync } from 'child_process'
import { createServer } from 'vite'

const [node, script, command, ...args] = process.argv

async function main() {
  switch (command) {
    case 'dev':
      await dev()
      break
    case 'build':
      await build()
      break
    case 'create':
      await createProject(args[0])
      break
    case 'preview':
      await preview()
      break
    default:
      console.log(`
Flare v0.1.0 — A compiled, signal-reactive web framework

Usage:
  flare dev          Start development server
  flare build        Build for production
  flare preview      Preview production build
  flare create <name>  Create a new project
      `)
  }
}

async function dev() {
  const server = await createServer({
    root: process.cwd(),
    plugins: [await import('@flare/vite-plugin').then(m => m.default())],
    server: { port: 5173 }
  })
  await server.listen()
  server.printUrls()
}

async function build() {
  const { build } = await import('vite')
  await build({
    root: process.cwd(),
    plugins: [await import('@flare/vite-plugin').then(m => m.default())]
  })
  console.log('Flare build complete.')
}

async function preview() {
  const { preview } = await import('vite')
  const server = await preview({
    root: process.cwd(),
    preview: { port: 4173 }
  })
  server.printUrls()
}

async function createProject(name) {
  if (!name) {
    console.error('Usage: flare create <project-name>')
    process.exit(1)
  }

  const dir = resolve(process.cwd(), name)
  if (existsSync(dir)) {
    console.error(`Directory ${name} already exists.`)
    process.exit(1)
  }

  mkdirSync(dir, { recursive: true })
  mkdirSync(join(dir, 'src', 'routes'), { recursive: true })
  mkdirSync(join(dir, 'public'), { recursive: true })

  writeFileSync(join(dir, 'package.json'), JSON.stringify({
    name,
    version: '0.0.0',
    private: true,
    type: 'module',
    scripts: {
      dev: 'flare dev',
      build: 'flare build',
      preview: 'flare preview'
    },
    dependencies: {
      '@flare/runtime': 'latest',
      'flare': 'latest'
    }
  }, null, 2))

  writeFileSync(join(dir, 'vite.config.js'), `
import { defineConfig } from 'vite'
import flare from '@flare/vite-plugin'

export default defineConfig({
  plugins: [flare()]
})`.trimStart())

  writeFileSync(join(dir, 'src/routes/+page.jsx'), `
export default function Home() {
  const count = $signal(0)
  const doubled = $derived(() => count() * 2)
  return (
    <div>
      <h1>Welcome to Flare</h1>
      <p>Count: {count()} — Doubled: {doubled()}</p>
      <button onClick={() => count.set(count() + 1)}>
        Increment
      </button>
    </div>
  )
}`.trimStart())

  writeFileSync(join(dir, 'index.html'), `
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>${name}</title>
</head>
<body>
  <div id="app"></div>
  <script type="module" src="/src/main.jsx"></script>
</body>
</html>`.trimStart())

  writeFileSync(join(dir, 'src/main.jsx'), `
import { mount } from '@flare/runtime'
import Home from './routes/+page.jsx'

mount(Home, '#app')`.trimStart())

  console.log(`\nCreated Flare project: ${name}`)
  console.log(`  cd ${name}`)
  console.log(`  npm install`)
  console.log(`  npm run dev`)
}

main().catch(err => {
  console.error(err)
  process.exit(1)
})
