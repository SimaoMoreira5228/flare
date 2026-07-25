import { describe, it, expect, vi } from "vitest";
import {
	$signal,
	$effect,
	setResumableValues,
	clearResumableValues,
} from "../src/signals.js";
import { registerHandler, resolveHandler } from "../src/resumable.js";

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

describe("resumable", () => {
	it("supports named signal with resumable value", () => {
		setResumableValues({ signals: { count: 42 } });
		const s = $signal("count", 0);
		expect(s()).toBe(42);
		clearResumableValues();
	});

	it("ignores resumable values after clear", () => {
		setResumableValues({ signals: { count: 42 } });
		clearResumableValues();
		const s = $signal("count", 0);
		expect(s()).toBe(0);
	});

	it("registerHandler stores and resolveHandler retrieves", () => {
		const fn = () => 42;
		registerHandler("h_test", fn);
		expect(resolveHandler("h_test")).toBe(fn);
	});

	it("resolveHandler returns null for unknown handler", () => {
		expect(resolveHandler("unknown")).toBeNull();
	});
});
