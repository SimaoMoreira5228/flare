export default function FeatureList() {
	const features = [
		{ title: "One", desc: "First feature" },
		{ title: "Two", desc: "Second feature" },
	];
	return (
		<section>
			<h1>Features</h1>
			{features.map((f) => (
				<div>
					<h2>{f.title}</h2>
					<p>{f.desc}</p>
				</div>
			))}
		</section>
	);
}
