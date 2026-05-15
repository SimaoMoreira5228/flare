export default function Counter() {
	const count = $signal(0);
	const doubled = $derived(() => count() * 2);

	return (
		<div>
			<h1>Counter</h1>
			<p>Count: {count()}</p>
			<p>Doubled: {doubled()}</p>
			<button type="button" onClick={() => count.set(count() + 1)}>
				+1
			</button>
		</div>
	);
}
