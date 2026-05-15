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

	let fl_source = r#"
        <script>
            let count = $signal(0);
            let doubled = $derived(() => count() * 2);
        </script>
        
        <style scoped>
            .counter { color: red; }
        </style>
        
        <div class="counter">
            <h1>FL Counter</h1>
            <p>Count: {count()}</p>
            <p>Doubled: {doubled()}</p>
            <button on:click={() => count.set(count() + 1)}>+1</button>
            <slot name="footer" />
        </div>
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
		let compiler = Compiler::new().target(BuildTarget::Client).optimize(true);
		b.iter(|| {
			let source = SourceFile::Jsx {
				path: "bench.jsx".to_string(),
				content: jsx_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_fl", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client).optimize(true);
		b.iter(|| {
			let source = SourceFile::Fl {
				path: "bench.fl".to_string(),
				content: fl_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.bench_function("compile_remote", |b| {
		let compiler = Compiler::new().target(BuildTarget::Client).optimize(true);
		b.iter(|| {
			let source = SourceFile::Remote {
				path: "bench.ts".to_string(),
				content: remote_source.to_string(),
			};
			compiler.compile(black_box(source)).unwrap()
		});
	});

	group.finish();
}

criterion_group!(benches, bench_compiler);
criterion_main!(benches);
