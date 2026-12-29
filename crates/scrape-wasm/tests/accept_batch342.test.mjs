/**
 * Acceptance tests for #368, #369, #387, #390, #391, #392, #406, #409 and #410 in WASM.
 *
 * Runs the built package through its JavaScript glue: `mise run wasm:build`, then
 * `node --test crates/scrape-wasm/tests/accept_batch342.test.mjs`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import {
	CompiledSelector,
	initSync,
	parseBatch,
	Soup,
	SoupConfig,
} from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

const HTML = "<div id=d class=k><p>a</p><p>b</p></div>";
const NOT_STRINGS = [undefined, null, 5, {}, ["a"], true];

function assertStillWorks() {
	assert.strictEqual(new Soup("<p>ok</p>").find("p").text, "ok");
}

/** Every exported function or method that takes a string, with that parameter varied. */
function stringParameters() {
	const soup = new Soup(HTML);
	const tag = soup.find("div");
	const calls = {
		"new Soup": (v) => new Soup(v),
		parseFragment: (v) => Soup.parseFragment(v),
		compile: (v) => CompiledSelector.compile(v),
		"selectAttr selector": (v) => soup.selectAttr(v, "id"),
		"selectAttr attr": (v) => soup.selectAttr("p", v),
		"tag.selectAttr selector": (v) => tag.selectAttr(v, "id"),
		"tag.selectAttr attr": (v) => tag.selectAttr("p", v),
	};
	for (const name of ["find", "findAll", "select", "selectText"]) {
		calls[`soup.${name}`] = (v) => soup[name](v);
	}
	for (const name of [
		"get",
		"attr",
		"hasAttr",
		"hasClass",
		"closest",
		"find",
		"findAll",
		"select",
		"childrenByName",
		"childrenByClass",
		"selectText",
		"matches",
	]) {
		calls[`tag.${name}`] = (v) => tag[name](v);
	}
	return calls;
}

describe("batch 342", () => {
	it("throws a TypeError for a wrong or missing string argument", () => {
		for (const [name, call] of Object.entries(stringParameters())) {
			for (const value of NOT_STRINGS) {
				assert.throws(
					() => call(value),
					{ name: "TypeError", message: /string expected/ },
					`${name}(${JSON.stringify(value)})`,
				);
			}
		}
		assertStillWorks();
	});

	it("throws an Error with the core text for an invalid selector", () => {
		const soup = new Soup(HTML);
		for (const call of [
			() => soup.find("div["),
			() => soup.find("div").closest("div["),
			() => CompiledSelector.compile("div["),
		]) {
			assert.throws(call, {
				name: "Error",
				message: /^invalid selector at line 1, column 4: ./,
			});
		}
	});

	it("requires an array of strings in parseBatch", () => {
		for (const documents of [
			"<p>",
			undefined,
			5,
			{ length: 1, 0: "x" },
			[5],
			["a", null],
		]) {
			assert.throws(
				() => parseBatch(documents),
				`parseBatch(${JSON.stringify(documents)})`,
			);
		}
		assert.deepStrictEqual(
			parseBatch(["<p>a</p>", "<p>b</p>"]).map((soup) => soup.find("p").text),
			["a", "b"],
		);
		assertStillWorks();
	});

	it("applies a config in parseBatch", () => {
		const config = new SoupConfig();
		config.includeComments = true;
		assert.match(
			parseBatch(["<p><!--c--></p>"], config)[0].toHtml(),
			/<!--c-->/,
		);
		config.maxDepth = 2;
		assert.throws(() => parseBatch(["<div><div><div>"], config), /document 0/);
	});

	it("lets one config serve any number of documents", () => {
		const config = new SoupConfig();
		config.maxDepth = 100;
		new Soup("<p>a</p>", config);
		new Soup("<p>b</p>", config);
		Soup.parseFragment("<p>c</p>", "div", config);
		parseBatch(["<p>d</p>"], config);
		assert.strictEqual(config.maxDepth, 100);
		config.free();
		assert.throws(() => new Soup("<p>e</p>", config));
		assertStillWorks();
	});

	it("validates the numeric setter", () => {
		const config = new SoupConfig();
		config.maxDepth = 7;
		for (const value of [
			-1,
			1.5,
			Number.NaN,
			Number.POSITIVE_INFINITY,
			2 ** 32,
		]) {
			assert.throws(
				() => (config.maxDepth = value),
				{ name: "RangeError" },
				`${value}`,
			);
		}
		for (const value of [null, undefined, "100", true]) {
			assert.throws(
				() => (config.maxDepth = value),
				{ name: "TypeError" },
				`${value}`,
			);
		}
		assert.strictEqual(config.maxDepth, 7);
	});

	it("validates the boolean setters", () => {
		const config = new SoupConfig();
		for (const option of [
			"strictMode",
			"preserveWhitespace",
			"includeComments",
		]) {
			for (const value of [null, undefined, 1, "true"]) {
				assert.throws(
					() => (config[option] = value),
					{ name: "TypeError" },
					`${option} ${value}`,
				);
			}
		}
	});

	it("validates a config argument", () => {
		for (const config of [5, "x", true]) {
			assert.throws(
				() => new Soup("<p>", config),
				{ name: "TypeError" },
				`${config}`,
			);
		}
		for (const config of [undefined, null]) {
			new Soup("<p>", config);
			Soup.parseFragment("<p>", config, config);
		}
		assert.throws(() => new Soup("<p>", { maxDepth: -1 }), {
			name: "RangeError",
		});
		assert.throws(() => new Soup("<p>", { maxDepth: null }), {
			name: "TypeError",
		});
		assert.throws(() => Soup.parseFragment("<p>", 5), { name: "TypeError" });
		assertStillWorks();
	});

	it("compares elements with equals", () => {
		const soup = new Soup(HTML);
		const first = soup.find("p");
		assert.strictEqual(first.equals(soup.findAll("p")[0]), true);
		assert.strictEqual(first.equals(soup.findAll("p")[1]), false);
		assert.strictEqual(first.equals(new Soup(HTML).find("p")), false);
	});

	it("tests an element against a selector", () => {
		const p = new Soup(HTML).findAll("p")[1];
		assert.strictEqual(p.matches("div > p:nth-child(2)"), true);
		assert.strictEqual(p.matches("span"), false);
		assert.strictEqual(p.matchesCompiled(CompiledSelector.compile("p")), true);
	});
});
