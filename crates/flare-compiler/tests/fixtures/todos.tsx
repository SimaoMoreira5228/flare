interface Todo {
	id: number;
	text: string;
	done: boolean;
}

export default function TodoList() {
	const todos = $signal<Todo[]>([]);
	const filter = $signal<string>("all");
	const filtered = $derived(() => {
		const items = todos();
		switch (filter()) {
			case "active":
				return items.filter((t) => !t.done);
			case "done":
				return items.filter((t) => t.done);
			default:
				return items;
		}
	});

	return (
		<div>
			<h1>Todos</h1>
			<div>
				<button type="button" onClick={() => filter.set("all")}>
					All
				</button>
				<button type="button" onClick={() => filter.set("active")}>
					Active
				</button>
				<button type="button" onClick={() => filter.set("done")}>
					Done
				</button>
			</div>
			<ul>
				{filtered().map((todo) => (
					<li>{todo.text}</li>
				))}
			</ul>
		</div>
	);
}
