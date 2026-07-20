import { readFileSync, writeFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { gzipSync, brotliCompressSync } from "node:zlib";

const COMPRESSIBLE = [
	".html",
	".js",
	".css",
	".svg",
	".json",
	".xml",
	".txt",
	".ico",
	".webmanifest",
];

function isCompressible(file) {
	return COMPRESSIBLE.some((ext) => file.endsWith(ext));
}

export function compressDir(dir) {
	const files = [];

	function walk(d) {
		for (const entry of readdirSync(d)) {
			const full = join(d, entry);
			if (statSync(full).isDirectory()) {
				walk(full);
			} else if (isCompressible(full)) {
				files.push(full);
			}
		}
	}

	if (!statSync(dir).isDirectory()) return;
	walk(dir);

	for (const file of files) {
		const data = readFileSync(file);

		try {
			const gzipped = gzipSync(data, { level: 9 });
			writeFileSync(`${file}.gz`, gzipped);
		} catch (_e) {
			// gzip failed, skip
		}

		try {
			const br = brotliCompressSync(data);
			writeFileSync(`${file}.br`, br);
		} catch (_e) {
			// brotli failed, skip
		}
	}
}
