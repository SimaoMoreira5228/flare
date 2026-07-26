import { spawn as spawnProcess } from "node:child_process";
import {
	existsSync,
	writeFileSync,
	unlinkSync,
	mkdtempSync,
	readdirSync,
	rmdirSync,
} from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";

const __dirname = dirname(fileURLToPath(import.meta.url));
const LARGE_FILE_THRESHOLD = 51200;

export function findCompiler(optPath) {
	if (optPath) return optPath;
	const env = process.env.FLARE_COMPILER_PATH;
	if (env) return env;
	const root = resolve(__dirname, "../../..");
	const candidates = [
		`${root}/target/debug/flare-dev`,
		`${root}/target/release/flare-dev`,
	];
	for (const path of candidates) {
		if (existsSync(path)) return path;
	}
	return null;
}

export function createCompilerClient(opts = {}) {
	const pending = new Map();
	let reqId = 0;
	let compilerProcess = null;
	let tempDir = null;
	let restartTimer = null;

	function cleanupOldDirs() {
		try {
			const tmp = tmpdir();
			for (const entry of readdirSync(tmp)) {
				if (entry.startsWith("flare-ipc-")) {
					const full = join(tmp, entry);
					try {
						for (const f of readdirSync(full)) unlinkSync(join(full, f));
						rmdirSync(full);
					} catch {}
				}
			}
		} catch {}
	}

	if (opts.tempDir) {
		tempDir = opts.tempDir;
	} else {
		try {
			tempDir = mkdtempSync("flare-ipc-");
			cleanupOldDirs();
		} catch {
			tempDir = null;
		}
	}

	function rejectAllPending(error) {
		for (const [id, entry] of pending) {
			pending.delete(id);
			entry.reject(error);
		}
	}

	function spawn() {
		if (compilerProcess) return compilerProcess;
		if (!opts.compilerPath) {
			console.warn(
				"[flare] Compiler binary not found. Run `cargo build -p flare-dev` first.",
			);
			return null;
		}

		clearTimeout(restartTimer);

		const proc = spawnProcess(opts.compilerPath, ["--watch-json"], {
			stdio: ["pipe", "pipe", "inherit"],
		});

		proc.on("exit", (_code) => {
			compilerProcess = null;
			rejectAllPending(new Error("Compiler process crashed"));
			if (opts.onRestart?.()) {
				restartTimer = setTimeout(() => spawn(), 500);
			}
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
						console.warn("[flare] Failed to parse compiler response:", _e);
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

	function send(idVal, path, code, target, routeParams = []) {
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

			const proc = compilerProcess || spawn();
			if (!proc) {
				pending.delete(idVal);
				clearTimeout(timeout);
				reject(new Error("Compiler not available"));
				return;
			}

			const payload =
				code.length > LARGE_FILE_THRESHOLD && tempDir
					? {
							id: idVal,
							path,
							code: null,
							target,
							codeFile: writeTempFile(code),
							route_params: routeParams,
						}
					: { id: idVal, path, code, target, route_params: routeParams };

			const msg = JSON.stringify(payload);
			const buf = Buffer.from(msg);
			const lenBuf = Buffer.alloc(4);
			lenBuf.writeUInt32BE(buf.length);
			proc.stdin.write(lenBuf);
			proc.stdin.write(buf);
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

	function cleanup() {
		clearTimeout(restartTimer);
		if (tempDir?.includes("flare-ipc-")) {
			try {
				for (const f of readdirSync(tempDir)) unlinkSync(join(tempDir, f));
				rmdirSync(tempDir);
			} catch {}
		}
	}

	function getReqId() {
		return ++reqId;
	}

	return { spawn, send, cleanup, getReqId };
}
