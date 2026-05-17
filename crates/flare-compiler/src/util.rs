pub fn hash_string(s: &str) -> String {
	use std::collections::hash_map::DefaultHasher;
	use std::hash::{Hash, Hasher};
	let mut hasher = DefaultHasher::new();
	s.hash(&mut hasher);
	format!("{:x}", hasher.finish())
}

pub fn capitalize(s: &str) -> String {
	let mut c = s.chars();
	match c.next() {
		None => String::new(),
		Some(f) => f.to_uppercase().to_string() + c.as_str(),
	}
}
