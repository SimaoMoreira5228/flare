import { spawn } from 'child_process'
import { existsSync } from 'fs'
import { resolve, relative } from 'path'
import { createRequire } from 'module'

const require = createRequire(import.meta.url)

const FLARE_EXTENSIONS = ['.jsx', '.tsx', '.fl']

export default function flarePlugin(opts = {}) {
	const compilerPath = opts.compilerPath || findCompiler()
	let compilerProcess = null
	let compileQueue = []
	let isReady = false

	function getCompiler() {
		if (!compilerProcess && existsSync(compilerPath)) {
			compilerProcess = spawn(compilerPath, ['--watch'], {
				stdio: ['pipe', 'pipe', 'inherit'],
			})

			compilerProcess.on('exit', (code) => {
				compilerProcess = null
				isReady = false
			})

			let buffer = ''
			compilerProcess.stdout.on('data', (data) => {
				buffer += data.toString()
				const lines = buffer.split('\n')
				buffer = lines.pop() || ''
				for (const line of lines) {
					if (!line.trim()) continue
					const resolve = compileQueue.shift()
					if (resolve) {
						try {
							resolve(JSON.parse(line))
						} catch {
							resolve({ js_code: `// Flare parse error\n`, dts_code: null, css_code: null })
						}
					}
				}
			})

			isReady = true
		}
		return compilerProcess
	}

	return {
		name: '@flare/vite-plugin',
		enforce: 'pre',

		buildStart() {
			getCompiler()
		},

		async transform(code, id) {
			const ext = extname(id)
			if (!FLARE_EXTENSIONS.includes(ext)) return null

			const proc = getCompiler()
			if (!proc) {
				return {
					code: `// Flare: compiler not built at ${compilerPath}
export default function Component() { return [] }`,
					map: null,
				}
			}

			return new Promise((resolve) => {
				compileQueue.push(resolve)
				proc.stdin.write(`compile:${id}\x00${code}\n`)
			}).then((result) => ({
				code: result.js_code,
				map: null,
			}))
		},

		handleHotUpdate(ctx) {
			const ext = extname(ctx.file)
			if (FLARE_EXTENSIONS.includes(ext)) {
				ctx.server.ws.send({ type: 'full-reload', path: '*' })
			}
		},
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
