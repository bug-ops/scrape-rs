/**
 * Runs `js_argument_cases.json` against one JavaScript binding (#430).
 *
 * The Node.js and WASM runners both call {@link runArgumentCases}, so the two bindings cannot
 * drift apart in what they throw on and what they accept.
 */

const assert = require("node:assert");
const { describe, it } = require("node:test");

const suite = require("./js_argument_cases.json");

const OPTIONS = ["maxDepth", "strictMode", "preserveWhitespace", "includeComments"];
const WITHOUT_ARGUMENTS = new Set(["constructor", "free", "toHtml"]);

function methodNames(object) {
	return Object.entries(Object.getOwnPropertyDescriptors(object))
		.filter(([name, { value }]) => typeof value === "function" && !WITHOUT_ARGUMENTS.has(name))
		// wasm-bindgen keeps its own glue under this prefix.
		.filter(([name]) => !name.startsWith("__"))
		.map(([name]) => name);
}

/**
 * @param {object} binding - `Soup`, `CompiledSelector`, `parseBatch`, `parseBatchBytes` and,
 *   for WASM, `SoupConfig` of the binding under test
 * @param {"node" | "wasm"} binding.runtime - decides the skipped calls and the error assertions
 * @param {string} [binding.file] - a readable file, for `Soup.fromFile`
 */
function runArgumentCases(binding) {
	const { runtime, file, Soup, SoupConfig, CompiledSelector, parseBatch, parseBatchBytes } =
		binding;
	const soup = new Soup(suite.html);
	const tag = soup.find("div");
	const compiled = CompiledSelector.compile("p");
	const tokens = {
		$undefined: undefined,
		$NaN: Number.NaN,
		$Infinity: Number.POSITIVE_INFINITY,
		$function: () => {},
		$compiled: compiled,
		$tag: tag,
		$soup: soup,
		$file: file,
		$bytes: Buffer.from("<p>x</p>"),
	};

	const decode = (value) => {
		if (typeof value === "string") {
			return Object.hasOwn(tokens, value) ? tokens[value] : value;
		}
		if (Array.isArray(value)) {
			return value.map(decode);
		}
		if (value === null || typeof value !== "object") {
			return value;
		}
		return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, decode(item)]));
	};

	const argumentList = (args) => {
		const end = args.indexOf("$missing");
		return (end < 0 ? args : args.slice(0, end)).map(decode);
	};

	const statics = {
		"new Soup": (...args) => new Soup(...args),
		parseBatch,
		parseBatchBytes,
		"Soup.parseXml": (...args) => Soup.parseXml(...args),
		"Soup.parseFragmentBytes": (...args) => Soup.parseFragmentBytes(...args),
		"Soup.parseFragment": (...args) => Soup.parseFragment(...args),
		"Soup.fromFile": (...args) => Soup.fromFile(...args),
		"Soup.parseAsync": (...args) => Soup.parseAsync(...args),
		"Soup.fromFileAsync": (...args) => Soup.fromFileAsync(...args),
		"Soup.fromBytes": (...args) => Soup.fromBytes(...args),
		"CompiledSelector.compile": (...args) => CompiledSelector.compile(...args),
	};
	const receivers = { soup, tag };

	const skipped = (call) => runtime === "wasm" && suite.nodeOnly.includes(call);

	const resolve = (call) => {
		if (Object.hasOwn(statics, call)) {
			return statics[call];
		}
		const [receiver, method] = call.split(".");
		// A missing method would throw too, and satisfy every case that expects an error.
		assert.strictEqual(typeof receivers[receiver]?.[method], "function", `${call} exists`);
		return (...args) => receivers[receiver][method](...args);
	};

	const check = (run, error, label) => {
		if (error === null) {
			assert.doesNotThrow(run, label);
		} else if (runtime === "wasm") {
			assert.throws(run, { name: error }, label);
		} else {
			assert.throws(run, label);
		}
	};

	const label = (call, args) =>
		`${call}(${args.map((arg) => JSON.stringify(arg)).join(", ")})`;

	const expanded = suite.cases.flatMap(({ calls, args, error }) => {
		const index = args.findIndex((arg) => typeof arg?.each === "string");
		const variants =
			index < 0 ? [args] : suite.sets[args[index].each].map((value) => args.with(index, value));
		return calls.flatMap((call) => variants.map((variant) => ({ call, args: variant, error })));
	});

	describe(`shared argument cases (${runtime})`, () => {
		it("throws or accepts as listed for every call", () => {
			for (const { call, args, error } of expanded.filter(({ call }) => !skipped(call))) {
				const run = resolve(call);
				check(() => run(...argumentList(args)), error, label(call, args));
			}
		});

		it("checks the config of every call that takes one", () => {
			for (const [call, leading] of Object.entries(suite.configCalls)) {
				if (skipped(call)) {
					continue;
				}
				const run = resolve(call);
				for (const { value, error } of suite.configs) {
					const args = [...leading, value];
					check(() => run(...argumentList(args)), error, label(call, args));
				}
			}
		});

		it("lists every method that takes arguments", () => {
			const listed = new Set(expanded.map(({ call }) => call));
			const exported = [
				...methodNames(Soup.prototype).map((name) => `soup.${name}`),
				...methodNames(Object.getPrototypeOf(tag)).map((name) => `tag.${name}`),
				...methodNames(Soup).map((name) => `Soup.${name}`),
				...methodNames(CompiledSelector).map((name) => `CompiledSelector.${name}`),
			];
			assert.deepStrictEqual(
				exported.filter((call) => !listed.has(call)),
				[],
			);
		});

		// Node.js takes a plain object as the config, so only WASM has setters.
		if (runtime === "wasm") {
			it("applies the same checks in the SoupConfig setters", () => {
				const config = new SoupConfig();
				for (const { value, error } of suite.configs) {
					for (const option of OPTIONS.filter((name) => value?.[name] !== undefined)) {
						const assigned = decode(value[option]);
						// Only a setter rejects `undefined`, and only parsing rejects a depth of 0.
						let expected = error === "Error" ? null : error;
						if (assigned === undefined) {
							expected = "TypeError";
						}
						check(
							() => {
								config[option] = assigned;
							},
							expected,
							`${option} = ${JSON.stringify(value[option])}`,
						);
					}
				}
			});
		}

		it("leaves the binding usable", () => {
			assert.strictEqual(new Soup("<p>ok</p>").find("p").text, "ok");
		});
	});
}

module.exports = { runArgumentCases };
