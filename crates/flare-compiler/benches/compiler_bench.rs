use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use flare_compiler::Compiler;
use flare_compiler::codegen::BuildTarget;
use flare_compiler::parser::SourceFile;

fn bench_compiler(c: &mut Criterion) {
	let mut group = c.benchmark_group("flare-compiler");

	let jsx_source = r#"
        function Counter() {
            const count = $signal(0);
            return (
                <div class="counter">
                    <h1>JSX Counter</h1>
                    <p>Count: {count()}</p>
                    <button onClick={() => count.set(count() + 1)}>+1</button>
                </div>
            );
        }
    "#;

	let flare_source = r#"
        let count = $signal(0);
        let doubled = $derived(() => count() * 2);

        <style>
            .counter { color: red; }
        </style>

        <div class="counter">
            <h1>Flare Counter</h1>
            <p>Count: {count()}</p>
            <p>Doubled: {doubled()}</p>
            <button @click={() => count.set(count() + 1)}>+1</button>
            {children()}
        </div>
    "#;

	let large_jsx_source = {
		let mut s = String::from("function LargeList() { const items = $signal([]); return (\n<div>\n");
		for i in 0..100 {
			s.push_str(&format!("<div class=\"item-{}\">\n", i));
			s.push_str(&format!("<span>Item {}</span>\n", i));
			s.push_str(&format!("<button onClick={{}}>Edit {}</button>\n", i));
			s.push_str("</div>\n");
		}
		s.push_str("</div>\n); }");
		s
	};

	let complex_css = r#"
        .card { background: white; border-radius: 8px; }
        .card:hover { box-shadow: 0 2px 8px rgba(0,0,0,0.1); }
        .card::before { content: "★"; color: gold; }
        .card::after { content: ""; display: table; clear: both; }
        :is(.card, .tile) { padding: 16px; }
        .card:has(.active) { border-color: blue; }
        .card > .header { font-size: 1.2em; }
        @media (min-width: 768px) {
            .card { display: flex; }
            .card > .sidebar { width: 240px; }
        }
        @keyframes fadeIn {
            from { opacity: 0; }
            to { opacity: 1; }
        }
    "#;

	let remote_source = r#"
        import { query, command } from 'flare/remote';
        import * as v from 'valibot';

        export const getPost = query(v.string(), async (slug) => {
            return { slug, title: "Bench" };
        });

        export const createPost = command(async (data) => {
            return { id: 1 };
        });
    "#;

	group.bench_function("compile_jsx", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client);
		b.iter(|| {
			let source = SourceFile::Jsx {
				path: "bench.jsx".to_string(),
				content: jsx_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_flare", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client);
		b.iter(|| {
			let source = SourceFile::Flare {
				path: "bench.flare".to_string(),
				content: flare_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_remote", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client);
		b.iter(|| {
			let source = SourceFile::Remote {
				path: "bench.ts".to_string(),
				content: remote_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_ssr_jsx", |b| {
		let compiler = Compiler::new().target(BuildTarget::Server);
		b.iter(|| {
			let source = SourceFile::Jsx {
				path: "bench.jsx".to_string(),
				content: jsx_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_ssr_flare", |b| {
		let compiler = Compiler::new().target(BuildTarget::Server);
		b.iter(|| {
			let source = SourceFile::Flare {
				path: "bench.flare".to_string(),
				content: flare_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_large_jsx", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client);
		b.iter(|| {
			let source = SourceFile::Jsx {
				path: "bench_large.jsx".to_string(),
				content: large_jsx_source.clone(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_css_scoping", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client);
		let flare_with_css = format!(
			r#"
        let count = $signal(0);
        <style>{}</style>
        <div class="card">{{count()}}</div>
        "#,
			complex_css
		);
		b.iter(|| {
			let source = SourceFile::Flare {
				path: "bench_css.flare".to_string(),
				content: flare_with_css.clone(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.finish();
}

criterion_group!(benches, bench_compiler);
criterion_main!(benches);
