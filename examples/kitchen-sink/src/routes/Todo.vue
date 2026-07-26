<template>
	<div class="vue-todo">
		<h3>Vue 3 Todo</h3>
		<div class="input-row">
			<input v-model="newItem" @keyup.enter="addItem" placeholder="Add an item..." />
			<button @click="addItem">Add</button>
		</div>
		<ul>
			<li v-for="(item, i) in items" :key="i">
				<span :class="{ done: item.done }" @click="item.done = !item.done">{{ item.text }}</span>
				<button class="remove" @click="items.splice(i, 1)">&times;</button>
			</li>
		</ul>
		<p v-if="items.length === 0" class="empty">No items yet. Add one above.</p>
		<p class="note">Mounted via @flare/interop as a Flare island (client:visible)</p>
	</div>
</template>

<script>
import { ref } from "vue";

export default {
	setup() {
		const newItem = ref("");
		const items = ref([]);
		const addItem = () => {
			const text = newItem.value.trim();
			if (!text) return;
			items.value.push({ text, done: false });
			newItem.value = "";
		};
		return { newItem, items, addItem };
	},
};
</script>

<style scoped>
.vue-todo { background: #fff; border-radius: 12px; padding: 1.5rem; box-shadow: 0 1px 3px rgba(0,0,0,0.1); }
.vue-todo h3 { margin: 0 0 1rem; color: #42b883; }
.input-row { display: flex; gap: 0.5rem; margin-bottom: 1rem; }
.input-row input { flex: 1; padding: 0.5rem; border: 1px solid #ddd; border-radius: 6px; font-size: 0.9rem; }
.input-row button { padding: 0.5rem 1rem; border: none; border-radius: 6px; background: #42b883; color: #fff; cursor: pointer; }
ul { list-style: none; padding: 0; margin: 0; }
li { display: flex; align-items: center; gap: 0.5rem; padding: 0.4rem 0; border-bottom: 1px solid #f3f4f6; }
li .done { text-decoration: line-through; color: #999; }
li span { flex: 1; cursor: pointer; }
li .remove { background: none; border: none; color: #e74c3c; cursor: pointer; font-size: 1.2rem; }
.empty { color: #999; font-size: 0.9rem; text-align: center; }
.note { font-size: 0.8rem; color: #999; margin: 0.5rem 0 0; }
</style>
