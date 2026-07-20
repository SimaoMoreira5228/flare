import { TraceMap } from "@jridgewell/trace-mapping";
import { readFileSync, existsSync } from "node:fs";
import { resolve } from "node:path";

const SOURCEMAP_CACHE = new Map();

function findSourceMap(sourcePath) {
	if (SOURCEMAP_CACHE.has(sourcePath)) {
		return SOURCEMAP_CACHE.get(sourcePath);
	}

	const mapPath = `${sourcePath}.map`;
	if (!existsSync(mapPath)) {
		SOURCEMAP_CACHE.set(sourcePath, null);
		return null;
	}

	try {
		const raw = readFileSync(mapPath, "utf-8");
		const tracer = new TraceMap(raw);
		SOURCEMAP_CACHE.set(sourcePath, tracer);
		return tracer;
	} catch {
		SOURCEMAP_CACHE.set(sourcePath, null);
		return null;
	}
}

export function remapStack(stack, cwd) {
	if (!stack) return stack;

	const lines = stack.split("\n");
	const remapped = lines.map((line) => {
		const match = line.match(/^\s+at\s+(?:(.+?)\s+)?\(?(.+?):(\d+):(\d+)\)?$/);
		if (!match) return line;

		const [, name, file, lineStr, colStr] = match;
		const lineNum = parseInt(lineStr, 10);
		const colNum = parseInt(colStr, 10);

		const absFile = file.startsWith("/")
			? file
			: resolve(cwd || process.cwd(), file);
		const tracer = findSourceMap(absFile);
		if (!tracer) return line;

		const original = originalPositionFor(tracer, lineNum, colNum);
		if (!original?.source) return line;

		const originalFile = original.source.replace(/^.*?src\//, "src/");
		return `    at ${name ? `${name} ` : ""}(${originalFile}:${original.line}:${original.column})`;
	});

	return remapped.join("\n");
}

function originalPositionFor(tracer, line, column) {
	try {
		return TraceMap.originalPositionFor(tracer, { line, column });
	} catch {
		return null;
	}
}
