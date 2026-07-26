const features = [
	{
		title: "Compiler-First",
		desc: "The Rust compiler resolves the reactive graph at build time.",
	},
	{
		title: "Fine-Grained Reactivity",
		desc: "Only the DOM nodes that depend on a changed signal update.",
	},
	{
		title: "Multi-Syntax",
		desc: "JSX, .flare, and .md files all normalize to the same IR.",
	},
	{
		title: "Real JavaScript",
		desc: "Use if, for, while, switch in templates.",
	},
];

function About() {
	return (
		<section style="max-width:720px;margin:0 auto;padding:2rem 1rem;font-family:system-ui,sans-serif">
			<h1 style="font-size:2rem;margin:0 0 0.5rem">About Flare</h1>
			<p style="color:#666;margin:0 0 2rem;line-height:1.6">
				Flare is a compiled, signal-reactive web framework with a Rust compiler
				core. This page is written in <strong>JSX</strong> — no build-time
				transformation to createElement.
			</p>

			{features.map((f) => (
				<div style="margin-bottom:1.5rem;padding:1rem;background:#fff;border-radius:8px;box-shadow:0 1px 3px rgba(0,0,0,0.1)">
					<h3 style="margin:0 0 0.3rem">{f.title}</h3>
					<p style="margin:0;color:#666;font-size:0.9rem">{f.desc}</p>
				</div>
			))}

			<a href="/" style="color:#667eea">
				Back to home
			</a>
		</section>
	);
}

export default About;
