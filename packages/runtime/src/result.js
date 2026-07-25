export class Result {
	constructor(ok, value) {
		this.ok = ok;
		if (ok) {
			this.value = value;
		} else {
			this.error = value;
		}
		Object.freeze(this);
	}

	get isOk() {
		return this.ok;
	}

	get isError() {
		return !this.ok;
	}

	map(fn) {
		return this.ok ? new Result(true, fn(this.value)) : this;
	}

	chain(fn) {
		return this.ok ? fn(this.value) : this;
	}

	match(handlers) {
		return this.ok ? handlers.ok(this.value) : handlers.error(this.error);
	}

	unwrap() {
		if (!this.ok) throw this.error;
		return this.value;
	}

	unwrapOr(defaultValue) {
		return this.ok ? this.value : defaultValue;
	}

	mapError(fn) {
		return this.ok ? this : new Result(false, fn(this.error));
	}

	static ok(value) {
		return new Result(true, value);
	}

	static error(err) {
		return new Result(false, err);
	}
}

export const $ok = Result.ok;
export const $error = Result.error;
