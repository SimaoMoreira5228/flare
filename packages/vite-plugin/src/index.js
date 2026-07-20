import { spawn } from "node:child_process";
import { existsSync, writeFileSync, unlinkSync, mkdtempSync } from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { generateManifest, generateServerModules } from "./manifest.js";

const __dirname = dirname(fileURLToPath(import.meta.url));
const LARGE_FILE_THRESHOLD = 51200;

function findCompiler(optPath) {
	if (optPath) return optPath;
	const env = process.env.FLARE_COMPILER_PATH;
	if (env) return env;
	const root = resolve(__dirname, "../../..");
	const candidates = [
		`${root}/target/release/flare-dev`,
		`${root}/target/debug/flare-dev`,
	];
	for (const path of candidates) {
		if (existsSync(path)) return path;
	}
	return null;
}

const FLARE_EXTENSIONS = [".jsx", ".tsx", ".fl", ".md", ".remote.ts"];

export default function flarePlugin(opts = {}) {
	const compilerPath = findCompiler(opts.compilerPath);
	const pending = new Map();
	const STYLES = new Map();
	let reqId = 0;
	let config = null;
	let tempDir = null;
	let compilerProcess = null;

	if (opts.tempDir) {
		tempDir = opts.tempDir;
	} else {
		try {
			tempDir = mkdtempSync("flare-ipc-");
		} catch {
			tempDir = null;
		}
	}

	function spawnCompiler() {
		if (compilerProcess) return compilerProcess;
		if (!compilerPath) return null;

		const proc = spawn(compilerPath, ["--watch-json"], {
			stdio: ["pipe", "pipe", "inherit"],
		});

		proc.on("exit", (_code) => {
			compilerProcess = null;
			setTimeout(() => {
				if (config?.command === "serve" && spawnCompiler()) {
					console.warn("[flare] Compiler restarted after exit");
				}
			}, 500);
		});

		let buffer = Buffer.alloc(0);
		proc.stdout.on("data", (data) => {
			buffer = Buffer.concat([buffer, data]);
			while (buffer.length >= 4) {
				const len = buffer.readUInt32BE(0);
				if (buffer.length >= 4 + len) {
					const payload = buffer.slice(4, 4 + len).toString();
					buffer = buffer.slice(4 + len);
					try {
						const msg = JSON.parse(payload);
						const entry = pending.get(msg.id);
						if (entry) {
							pending.delete(msg.id);
							entry.resolve(msg);
						}
					} catch (_e) {
						/* skip non-JSON output */
					}
				} else break;
			}
		});

		proc.on("error", () => {
			compilerProcess = null;
		});

		compilerProcess = proc;
		return proc;
	}

	function sendRequest(idVal, path, code, target) {
		return new Promise((resolve, reject) => {
			const timeout = setTimeout(() => {
				pending.delete(idVal);
				reject(new Error(`Compiler timeout for ${path}`));
			}, 30000);

			pending.set(idVal, {
				resolve: (msg) => {
					clearTimeout(timeout);
					resolve(msg);
				},
				reject: (err) => {
					clearTimeout(timeout);
					reject(err);
				},
			});

			const payload =
				code.length > LARGE_FILE_THRESHOLD && tempDir
					? {
							id: idVal,
							path,
							code: null,
							target,
							codeFile: writeTempFile(code),
						}
					: { id: idVal, path, code, target };

			const msg = JSON.stringify(payload);
			const buf = Buffer.from(msg);
			const lenBuf = Buffer.alloc(4);
			lenBuf.writeUInt32BE(buf.length);
			compilerProcess.stdin.write(lenBuf);
			compilerProcess.stdin.write(buf);
		});
	}

	function writeTempFile(content) {
		try {
			const p = join(
				tempDir,
				`req-${Date.now()}-${Math.random().toString(36).slice(2)}.tmp`,
			);
			writeFileSync(p, content);
			return p;
		} catch {
			return null;
		}
	}

	return {
		name: "@flare/vite-plugin",
		enforce: "pre",

		configResolved(c) {
			config = c;
		},

		buildStart() {
			spawnCompiler();
		},

		async buildEnd() {
			if (tempDir?.includes("flare-ipc-")) {
				try {
					const { readdirSync, rmdirSync } = await import("node:fs");
					for (const f of readdirSync(tempDir)) unlinkSync(join(tempDir, f));
					rmdirSync(tempDir);
				} catch {}
			}
		},

		resolveId(id) {
			if (id.startsWith("\0virtual:flare-style:")) return id;
			if (id === "virtual:flare-manifest") return "\0virtual:flare-manifest";
			if (id === "virtual:flare-manifest-server")
				return "\0virtual:flare-manifest-server";
		},

		load(id) {
			if (id.startsWith("\0virtual:flare-style:")) return STYLES.get(id) || "";
			if (id === "\0virtual:flare-manifest") {
				const routesDir = join(config.root, "src/routes");
				const manifest = generateManifest(routesDir);
				let code = "export const manifest = [\n";
				for (const route of manifest) {
					code += `  {
    path: ${JSON.stringify(route.path)},
    kind: ${JSON.stringify(route.kind)},
    loadComponent: () => import(${JSON.stringify(route.file)}),
  },\n`;
				}
				code += "];\n";
				return code;
			}
			if (id === "\0virtual:flare-manifest-server") {
				const routesDir = join(config.root, "src/routes");
				const serverModules = generateServerModules(routesDir);
				let code = "export const serverManifest = [\n";
				for (const mod of serverModules) {
					code += `  {
    path: ${JSON.stringify(mod.path)},
    loadServer: () => import(${JSON.stringify(mod.file)}),
  },\n`;
				}
				code += "];\n";
				return code;
			}
		},

		async transform(code, id, options) {
			const ext = extname(id);
			if (!FLARE_EXTENSIONS.includes(ext)) return null;

			const ssr = !!options?.ssr;
			const target = ssr ? "server" : "client";

			if (!ssr) {
				const serverEnvMatch = code.match(/process\.env\.SERVER_(\w+)/g);
				if (serverEnvMatch) {
					const unique = [...new Set(serverEnvMatch)];
					console.warn(
						`[flare] WARN: ${id} references server-only env vars: ${unique.join(", ")}. These will be exposed to the client at build time. Use a load function or server action to keep them server-side.`,
					);
				}
			}

			const proc = spawnCompiler();
			if (!proc) {
				console.warn(`[flare] Compiler not found at ${compilerPath}`);
				return {
					code: `// Flare: compiler not found\nexport default function Component() { return [] }`,
					map: null,
				};
			}

			const idVal = ++reqId;
			const result = await sendRequest(idVal, id, code, target);

			if (result.error) {
				console.error(`[flare] Compile error for ${id}:`, result.error);
				return { code: `export default function() { return [] }`, map: null };
			}

			let js = result.js_code;

			if (result.css_code) {
				const virtualId = `\0virtual:flare-style:${result.file_id}.css`;
				STYLES.set(virtualId, result.css_code);
				js = `import ${JSON.stringify(virtualId)};\n${js}`;
			}

			if (
				!ssr &&
				config?.command === "serve" &&
				FLARE_EXTENSIONS.includes(ext)
			) {
				js = `
import { hot as __hot } from "@flare/runtime";
${js.replace("export default function", "const __Component = function")}
export default __hot(__Component, ${JSON.stringify(id)});
if (import.meta.hot) { import.meta.hot.accept(); }
`;
			}

			return {
				code: js,
				map: result.js_map ? JSON.parse(result.js_map) : null,
			};
		},
	};
}

function extname(path) {
	const idx = path.lastIndexOf(".");
	return idx >= 0 ? path.slice(idx) : "";
}
