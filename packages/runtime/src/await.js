import { Result } from "./result.js";
import { $signal, $effect } from "./signals.js";

export function $await(promiseFn) {
	const s = $signal();
	$effect(() => {
		const p = typeof promiseFn === "function" ? promiseFn() : promiseFn;
		s.set();
		Promise.resolve(p).then(
			(v) => s.set(Result.ok(v)),
			(e) => s.set(Result.error(e)),
		);
	});
	return s;
}

$await.all = (...fns) => {
	const signals = fns.map(() => $signal());
	$effect(() => {
		const ps = fns.map((fn) => (typeof fn === "function" ? fn() : fn));
		for (const s of signals) s.set();
		Promise.all(ps).then(
			(vs) =>
				vs.forEach((v, i) => {
					signals[i].set(Result.ok(v));
				}),
			(e) =>
				signals.forEach((s) => {
					s.set(Result.error(e));
				}),
		);
	});
	return signals;
};

$await.settled = (...fns) => {
	const signals = fns.map(() => $signal());
	$effect(() => {
		const ps = fns.map((fn) => (typeof fn === "function" ? fn() : fn));
		for (const s of signals) s.set();
		Promise.allSettled(ps).then((results) => {
			results.forEach((r, i) => {
				signals[i].set(
					r.status === "fulfilled"
						? Result.ok(r.value)
						: Result.error(r.reason),
				);
			});
		});
	});
	return signals;
};
