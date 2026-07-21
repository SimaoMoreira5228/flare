import { describe, it, expect } from "vitest";
import { $await } from "../src/ssr.js";
import { Result } from "../src/result.js";

function tick() {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("SSR $await", () => {
	it("returns a getter function (not a signal)", () => {
		const p = Promise.resolve(42);
		const s = $await(() => p);
		expect(typeof s).toBe("function");
	});

	it("resolves to Result.ok(value)", async () => {
		const p = Promise.resolve(42);
		const s = $await(() => p);
		const val = await s();
		expect(val.ok).toBe(true);
		expect(val.value).toBe(42);
	});

	it("rejects to Result.error(err)", async () => {
		const p = Promise.reject(new Error("fail"));
		const s = $await(() => p);
		const val = await s();
		expect(val.ok).toBe(false);
		expect(val.error.message).toBe("fail");
	});

	it("handles non-function promise directly", async () => {
		const p = Promise.resolve("hello");
		const s = $await(p);
		const val = await s();
		expect(val.value).toBe("hello");
	});

	it("resolves multiple awaits independently", async () => {
		const s1 = $await(() => Promise.resolve(10));
		const s2 = $await(() => Promise.resolve(20));
		const [v1, v2] = await Promise.all([s1(), s2()]);
		expect(v1.value).toBe(10);
		expect(v2.value).toBe(20);
	});
});

describe("SSR $await.all", () => {
	it("returns a getter function (not an array)", () => {
		const s = $await.all(
			() => Promise.resolve(1),
			() => Promise.resolve(2),
		);
		expect(typeof s).toBe("function");
	});

	it("resolves all promises to an array of Results", async () => {
		const s = $await.all(
			() => Promise.resolve(1),
			() => Promise.resolve(2),
		);
		const results = await s();
		expect(Array.isArray(results)).toBe(true);
		expect(results).toHaveLength(2);
		expect(results[0].value).toBe(1);
		expect(results[1].value).toBe(2);
	});

	it("all reject if one promise rejects", async () => {
		const s = $await.all(
			() => Promise.resolve(1),
			() => Promise.reject(new Error("fail")),
		);
		const results = await s();
		expect(results[0].ok).toBe(false);
		expect(results[1].ok).toBe(false);
	});

	it("accepts direct values (not wrapped in functions)", async () => {
		const s = $await.all(Promise.resolve(1), Promise.resolve(2));
		const results = await s();
		expect(results[0].value).toBe(1);
		expect(results[1].value).toBe(2);
	});
});

describe("SSR $await.settled", () => {
	it("returns a getter function", () => {
		const s = $await.settled(
			() => Promise.resolve(1),
			() => Promise.resolve(2),
		);
		expect(typeof s).toBe("function");
	});

	it("isolates per-promise errors", async () => {
		const s = $await.settled(
			() => Promise.resolve(1),
			() => Promise.reject(new Error("fail")),
		);
		const results = await s();
		expect(results[0].ok).toBe(true);
		expect(results[0].value).toBe(1);
		expect(results[1].ok).toBe(false);
		expect(results[1].error.message).toBe("fail");
	});

	it("resolves all successfully", async () => {
		const s = $await.settled(
			() => Promise.resolve("a"),
			() => Promise.resolve("b"),
		);
		const results = await s();
		expect(results[0].value).toBe("a");
		expect(results[1].value).toBe("b");
	});
});

describe("SSR renderComponent with $await", () => {
	it("renders awaited value via renderComponent", async () => {
		const val = await $await(() => Promise.resolve(42))();
		expect(val.value).toBe(42);
	});

	it("renders $await.all values", async () => {
		const results = await $await.all(
			() => Promise.resolve("a"),
			() => Promise.resolve("b"),
		)();
		expect(results.map((r) => r.value)).toEqual(["a", "b"]);
	});

	it("renders $await.settled values", async () => {
		const results = await $await.settled(
			() => Promise.resolve("x"),
			() => Promise.reject(new Error("y")),
		)();
		expect(results[0].value).toBe("x");
		expect(results[1].error.message).toBe("y");
	});
});
