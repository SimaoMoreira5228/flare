import { bench, describe } from "vitest";
import { $signal, $derived, $effect, batch, root } from "../../src/signals.js";

function tick() {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("$signal", () => {
	bench("create signal", () => {
		$signal(0);
	});

	bench("read signal", () => {
		const s = $signal(42);
		s();
	});

	bench("set signal", () => {
		const s = $signal(0);
		s.set(1);
	});

	bench("create + read + set", () => {
		const s = $signal(0);
		s();
		s.set(1);
		s();
	});
});

describe("$derived", () => {
	bench("create derived", () => {
		const a = $signal(1);
		$derived(() => a() * 2);
	});

	bench("read derived triggers recompute", () => {
		const a = $signal(1);
		const b = $derived(() => a() * 2);
		b();
	});

	bench("derived with two deps", () => {
		const a = $signal(1);
		const b = $signal(2);
		const c = $derived(() => a() + b());
		c();
	});
});

describe("$effect", () => {
	bench("create effect", () => {
		const s = $signal(0);
		const eff = $effect(() => {
			s();
		});
		eff._dispose();
	});

	bench("effect re-runs on signal change", async () => {
		const s = $signal(0);
		let count = 0;
		const eff = $effect(() => {
			s();
			count++;
		});
		s.set(1);
		await tick();
		eff._dispose();
	});
});

describe("batch", () => {
	bench("batch multiple signal sets", () => {
		const a = $signal(0);
		const b = $signal(0);
		batch(() => {
			a.set(1);
			b.set(2);
		});
	});
});

describe("root", () => {
	bench("create root scope", () => {
		root(() => {});
	});

	bench("root with signal and cleanup", () => {
		root((cleanup) => {
			const s = $signal(0);
			return cleanup;
		});
	});
});

describe("$effect.onError", () => {
	bench("create safe effect", () => {
		const safe = $effect.onError(() => {});
		const s = $signal(0);
		const eff = safe(() => {
			s();
		});
		eff._dispose();
	});
});
