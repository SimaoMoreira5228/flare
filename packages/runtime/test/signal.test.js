import { describe, it, expect, vi } from "vitest";
import { $signal, $effect } from "../src/signals.js";

describe("$signal", () => {
	it("returns the initial value when called", () => {
		const s = $signal(42);
		expect(s()).toBe(42);
	});

	it("can set a new value", () => {
		const s = $signal(0);
		s.set(10);
		expect(s()).toBe(10);
	});

	it("can update using a function", () => {
		const s = $signal(5);
		s.update((v) => v * 2);
		expect(s()).toBe(10);
	});

	it("can pass an updater function to .set()", () => {
		const s = $signal(5);
		s.set((v) => v + 1);
		expect(s()).toBe(6);
	});

	it("does not notify subscribers when value is Object.is-equal", () => {
		const s = $signal(42);
		const eff = vi.fn(() => {
			s();
		});
		$effect(eff);
		eff.mockClear();
		s.set(42);
		expect(eff).not.toHaveBeenCalled();
	});

	it("supports undefined initial value", () => {
		const s = $signal(undefined);
		expect(s()).toBe(undefined);
	});

	it("supports null initial value", () => {
		const s = $signal(null);
		expect(s()).toBe(null);
	});

	it("supports object values", () => {
		const obj = { a: 1 };
		const s = $signal(obj);
		expect(s()).toBe(obj);
	});
});
