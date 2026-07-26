<script>
let { initial = 0 } = $props();
let count = $state(initial);
</script>

<div class="svelte-counter">
	<h3>Svelte 5 Counter</h3>
	<p class="count">{count}</p>
	<div class="actions">
		<button onclick={() => count++}>+</button>
		<button onclick={() => count--}>-</button>
		<button onclick={() => count = initial}>Reset</button>
	</div>
	<p class="note">Mounted via @flare/interop as a Flare island (client:visible)</p>
</div>

<style>
	.svelte-counter { background: #fff; border-radius: 12px; padding: 1.5rem; box-shadow: 0 1px 3px rgba(0,0,0,0.1); text-align: center; }
	.svelte-counter h3 { margin: 0 0 0.5rem; color: #ff3e00; }
	.svelte-counter .count { font-size: 2.5rem; font-weight: 700; margin: 0.5rem 0; color: #333; }
	.svelte-counter .actions { display: flex; gap: 0.5rem; justify-content: center; }
	.svelte-counter button { padding: 0.4rem 1rem; border: none; border-radius: 6px; cursor: pointer; font-size: 1rem; background: #f3f4f6; }
	.svelte-counter button:hover { background: #e5e7eb; }
	.svelte-counter .note { font-size: 0.8rem; color: #999; margin: 0.5rem 0 0; }
</style>
