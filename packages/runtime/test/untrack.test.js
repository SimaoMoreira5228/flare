import { describe, it, expect, vi } from "vitest";
import { $signal, $effect, untrack } from "../src/signals.js";

describe("untrack", () => {
	it("reads signal without creating dependency", () => {
		const s = $signal(0);
		const eff = vi.fn(() => {
			untrack(() => s());
		});
		$effect(eff);
		eff.mockClear();
		s.set(1);
		expect(eff).not.toHaveBeenCalled();
	});

	it("returns the function's return value", () => {
		const result = untrack(() => 42);
		expect(result).toBe(42);
	});
});
