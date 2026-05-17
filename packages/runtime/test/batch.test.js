import { describe, it, expect, vi } from "vitest";
import { $signal, $effect, batch } from "../src/signals.js";

function tick() {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("batch", () => {
	it("batches effect notifications", async () => {
		const s = $signal(0);
		const eff = vi.fn(() => {
			s();
		});
		$effect(eff);
		eff.mockClear();
		batch(() => {
			s.set(1);
			s.set(2);
			s.set(3);
		});
		await tick();
		expect(eff).toHaveBeenCalledTimes(1);
		expect(s()).toBe(3);
	});

	it("nested batch flushes after outer completes", async () => {
		const s = $signal(0);
		const eff = vi.fn(() => {
			s();
		});
		$effect(eff);
		eff.mockClear();
		batch(() => {
			s.set(1);
			batch(() => {
				s.set(2);
			});
		});
		await tick();
		expect(eff).toHaveBeenCalledTimes(1);
		expect(s()).toBe(2);
	});
});
