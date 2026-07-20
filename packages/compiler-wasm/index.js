import init, { compile_wasm } from "./flare_compiler.js";

let initialized = false;

export async function initCompiler() {
	if (!initialized) {
		await init();
		initialized = true;
	}
}

export function compile(sourceType, path, content, target = "client") {
	if (!initialized) {
		throw new Error(
			"Flare WASM compiler not initialized. Call initCompiler() first.",
		);
	}
	const result = compile_wasm(sourceType, path, content, target);
	return JSON.parse(result);
}
