import { execSync } from 'child_process'
import { existsSync, writeFileSync, mkdirSync } from 'fs'
import { resolve } from 'path'
import { createRequire } from 'module'

const require = createRequire(import.meta.url)
const FLARE_EXTENSIONS = ['.jsx', '.tsx', '.fl']

export default function flarePlugin(opts = {}) {
  const compilerPath = opts.compilerPath || findCompiler()
  const tmpDir = '/tmp/flare-compile'

  if (!existsSync(tmpDir)) {
    mkdirSync(tmpDir, { recursive: true })
  }

  return {
    name: '@flare/vite-plugin',
    enforce: 'pre',

    resolveId(id) {
      if (id === '@flare/runtime') {
        return this.resolve(require.resolve('@flare/runtime'))
      }
      return null
    },

    transform(code, id) {
      const ext = extname(id)
      if (!FLARE_EXTENSIONS.includes(ext)) return null

      try {
        const result = compileFlare(code, id, compilerPath, tmpDir)
        return {
          code: result.js_code,
          map: null
        }
      } catch (err) {
        this.error(`Flare compile error in ${relative(process.cwd(), id)}: ${err.message}`)
      }
    },

    handleHotUpdate(ctx) {
      const ext = extname(ctx.file)
      if (FLARE_EXTENSIONS.includes(ext)) {
        ctx.server.ws.send({ type: 'full-reload', path: '*' })
      }
    }
  }
}

function extname(path) {
  const idx = path.lastIndexOf('.')
  return idx >= 0 ? path.slice(idx) : ''
}

function findCompiler() {
  const candidates = [
    './target/release/flare-dev',
    './target/debug/flare-dev',
    '../target/release/flare-dev',
    '../target/debug/flare-dev',
  ]
  for (const path of candidates) {
    if (existsSync(resolve(path))) return resolve(path)
  }
  return resolve('./target/debug/flare-dev')
}

function compileFlare(code, id, compilerPath, tmpDir) {
  if (!existsSync(compilerPath)) {
    return {
      js_code: `// Flare: compiler not built at ${compilerPath}\nexport default function Component() { return [] }`,
      dts_code: null,
      css_code: null
    }
  }

  const ext = extname(id)
  const safeName = id.replace(/[^a-zA-Z0-9]/g, '_')
  const tmpFile = resolve(tmpDir, `${safeName}${ext}`)
  writeFileSync(tmpFile, code, 'utf-8')

  const output = execSync(`${compilerPath} ${tmpFile}`, {
    encoding: 'utf-8',
    maxBuffer: 10 * 1024 * 1024
  })

  return JSON.parse(output)
}
