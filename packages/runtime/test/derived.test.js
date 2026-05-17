import { describe, it, expect, vi } from "vitest";
import { $signal, $derived, batch } from "../src/signals.js";

describe("$derived", () => {
	it("computes value from signals", () => {
		const a = $signal(1);
		const b = $signal(2);
		const d = $derived(() => a() + b());
		expect(d()).toBe(3);
	});

	it("recomputes when dependency changes", () => {
		const a = $signal(1);
		const d = $derived(() => a() * 2);
		expect(d()).toBe(2);
		a.set(5);
		expect(d()).toBe(10);
	});

	it("does not recompute if not read", () => {
		const a = $signal(1);
		const fn = vi.fn(() => a() * 2);
		const d = $derived(fn);
		expect(fn).not.toHaveBeenCalled();
		a.set(5);
		expect(fn).not.toHaveBeenCalled();
		expect(d()).toBe(10);
		expect(fn).toHaveBeenCalledTimes(1);
	});

	it("chains deriveds", () => {
		const a = $signal(1);
		const b = $derived(() => a() * 2);
		const c = $derived(() => b() + 1);
		expect(c()).toBe(3);
		a.set(5);
		expect(c()).toBe(11);
	});

	it("recomputes once when multiple deps change in batch", () => {
		const a = $signal(1);
		const b = $signal(2);
		const fn = vi.fn(() => a() + b());
		const d = $derived(fn);
		d();
		fn.mockClear();
		batch(() => {
			a.set(10);
			b.set(20);
		});
		expect(d()).toBe(30);
	});
});
