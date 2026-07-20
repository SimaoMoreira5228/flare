import { describe, it, expect } from "vitest";
import { $await } from "../src/await.js";

function tick() {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("$await", () => {
	it("returns a signal getter", () => {
		const p = Promise.resolve(42);
		const s = $await(() => p);
		expect(typeof s).toBe("function");
	});

	it("starts as undefined (pending)", () => {
		const p = new Promise(() => {});
		const s = $await(() => p);
		expect(s()).toBeUndefined();
	});

	it("resolves to Result.ok(value)", async () => {
		const p = Promise.resolve(42);
		const s = $await(() => p);
		await tick();
		expect(s().isOk).toBe(true);
		expect(s().value).toBe(42);
	});

	it("rejects to Result.error(err)", async () => {
		const p = Promise.reject(new Error("fail"));
		const s = $await(() => p);
		await tick();
		expect(s().isError).toBe(true);
		expect(s().error.message).toBe("fail");
	});

	it("reads the result reactively via $effect", async () => {
		const p = Promise.resolve("hello");
		const s = $await(() => p);
		await tick();
		const captured = s();
		expect(captured.value).toBe("hello");
	});
});

describe("$await.all", () => {
	it("returns an array of signal getters", () => {
		const signals = $await.all(
			() => Promise.resolve(1),
			() => Promise.resolve(2),
		);
		expect(Array.isArray(signals)).toBe(true);
		expect(signals.length).toBe(2);
		for (const s of signals) {
			expect(typeof s).toBe("function");
		}
	});

	it("resolves all promises with Results", async () => {
		const signals = $await.all(
			() => Promise.resolve(1),
			() => Promise.resolve(2),
		);
		await tick();
		expect(signals[0]().value).toBe(1);
		expect(signals[1]().value).toBe(2);
	});

	it("all reject if one promise rejects", async () => {
		const signals = $await.all(
			() => Promise.resolve(1),
			() => Promise.reject(new Error("fail")),
		);
		await tick();
		expect(signals[0]().isError).toBe(true);
		expect(signals[1]().isError).toBe(true);
	});
});

describe("$await.settled", () => {
	it("isolates per-promise errors", async () => {
		const signals = $await.settled(
			() => Promise.resolve(1),
			() => Promise.reject(new Error("fail")),
		);
		await tick();
		expect(signals[0]().isOk).toBe(true);
		expect(signals[0]().value).toBe(1);
		expect(signals[1]().isError).toBe(true);
		expect(signals[1]().error.message).toBe("fail");
	});
});
