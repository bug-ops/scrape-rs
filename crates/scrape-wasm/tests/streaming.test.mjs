/**
 * Misuse, errors and edits of StreamingSoup (#372).
 *
 * Needs the built package: `mise run wasm:build`.
 */

import assert from "node:assert";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import { init, initSync, StreamingSoup } from "../pkg/scrape_wasm.js";

initSync({
	module: readFileSync(new URL("../pkg/scrape_wasm_bg.wasm", import.meta.url)),
});

const bytes = (text) => new TextEncoder().encode(text);
const decode = (data) => new TextDecoder().decode(data);

function run(soup, html) {
	return decode(soup.write(bytes(html))) + decode(soup.end());
}

describe("StreamingSoup errors", () => {
	it("throws a TypeError when a handler returns a promise", async () => {
		for (const register of ["onElement", "onText"]) {
			const soup = new StreamingSoup();
			soup[register]("p", async () => {
				await null;
				throw new Error("after the handler returned");
			});

			assert.throws(() => run(soup, "<p>x</p>"), {
				name: "TypeError",
				message: /synchronous/,
			});
			assert.throws(() => soup.end(), /failed/);
		}
		// An unhandled rejection would fail the test run here.
		await sleep(5);
	});

	it("throws any thrown value unchanged", () => {
		for (const thrown of [
			"text",
			5,
			null,
			undefined,
			{ a: 1 },
			new RangeError("r"),
		]) {
			for (const register of ["onElement", "onText"]) {
				const soup = new StreamingSoup();
				soup[register]("p", () => {
					throw thrown;
				});

				let caught = Symbol("nothing");
				try {
					run(soup, "<p>x</p>");
				} catch (error) {
					caught = error;
				}
				assert.strictEqual(caught, thrown);
				assert.throws(() => soup.end(), /failed/);
			}
		}
	});

	it("rejects calls from its own handlers and keeps the outer stream usable", () => {
		const soup = new StreamingSoup();
		let rejected = 0;
		soup.onElement("p", () => {
			for (const call of [
				() => soup.write(bytes("x")),
				() => soup.end(),
				() => soup.onElement("a", () => {}),
			]) {
				assert.throws(call, /while it processes a chunk/);
				rejected += 1;
			}
		});

		assert.strictEqual(run(soup, "<p></p>"), "<p></p>");
		assert.strictEqual(rejected, 3);
	});

	it("rejects registration after the first write and use after the end", () => {
		const soup = new StreamingSoup();
		soup.write(bytes("<p>"));
		assert.throws(() => soup.onText("p", () => {}), /before the first write/);
		soup.end();
		assert.throws(() => soup.write(bytes("<p>")), /ended/);
		assert.throws(() => soup.end(), /ended/);
	});

	it("rejects a kept element", () => {
		const soup = new StreamingSoup();
		let kept;
		soup.onElement("p", (el) => {
			kept = el;
		});
		run(soup, "<p></p>");

		for (const call of [
			() => kept.tagName(),
			() => kept.remove(),
			() => kept.before("x"),
		]) {
			assert.throws(call, /inside its handler/);
		}
	});

	it("checks its arguments and stays usable", () => {
		const soup = new StreamingSoup();
		for (const [call, name] of [
			[() => soup.onElement("div[", () => {}), "Error"],
			[() => soup.onElement("p", 5), "TypeError"],
			[() => soup.onElement("p"), "TypeError"],
			[() => soup.onText(5, () => {}), "TypeError"],
			[() => soup.write("<p>"), "TypeError"],
			[() => soup.write(), "TypeError"],
			[() => new StreamingSoup(5), "TypeError"],
			[() => new StreamingSoup({ maxMemory: -1 }), "RangeError"],
			[() => new StreamingSoup({ maxMemory: 2 ** 32 }), "RangeError"],
			[() => new StreamingSoup({ maxMemory: "1" }), "TypeError"],
		]) {
			assert.throws(call, { name }, `${call}`);
		}
		assert.throws(() => soup.onElement("div[", () => {}), /div\[/);

		let seen = 0;
		soup.onElement("p", (el) => {
			seen += 1;
			assert.throws(() => el.setAttribute("a b", "v"), /attribute name/);
			assert.throws(() => el.before(5), { name: "TypeError" });
			assert.throws(() => el.before("x", 5), { name: "TypeError" });
			assert.throws(() => el.before("x", { html: 1 }), { name: "TypeError" });
		});
		assert.strictEqual(run(soup, "<p></p>"), "<p></p>");
		assert.strictEqual(seen, 1);
	});

	it("reads and edits an element", () => {
		const soup = new StreamingSoup();
		soup.onElement("div", (el) => {
			assert.deepStrictEqual(el.attributes(), [["id", "a&b"]]);
			assert.strictEqual(el.getAttribute("missing"), undefined);
			el.prepend("<b>", { html: true });
			el.append("<c>");
		});
		soup.onElement("i", (el) => el.replace("<u></u>", { html: true }));
		soup.onElement("s", (el) => el.removeAndKeepContent());

		assert.strictEqual(
			run(soup, '<div id="a&amp;b">t</div><i>x</i><s>y</s>'),
			'<div id="a&amp;b"><b>t&lt;c&gt;</div><u></u>y',
		);
	});

	it("refuses to edit an element without an end tag", () => {
		const removing = new StreamingSoup();
		removing.onElement("li", (el) => el.remove());
		assert.throws(
			() => removing.write(Buffer.from("<ul><li>a<li>b</ul>")),
			/<li>/,
		);

		const appending = new StreamingSoup();
		appending.onElement("p", (el) => el.append("x"));
		appending.write(Buffer.from("<p>a"));
		assert.throws(() => appending.end(), /<p>/);
	});
});

describe("StreamingSoup method wrappers", () => {
	it("are installed once, however often the module is initialized", () => {
		const methods = () =>
			["onElement", "onText", "write", "end"].map(
				(name) => StreamingSoup.prototype[name],
			);
		const installed = methods();

		init();

		methods().forEach((method, index) => {
			assert.strictEqual(method, installed[index]);
		});
	});

	for (const register of ["onElement", "onText"]) {
		it(`register nothing when ${register} cannot hold the handler`, () => {
			const soup = Object.freeze(new StreamingSoup());
			let calls = 0;

			assert.throws(
				() =>
					soup[register]("p", () => {
						calls += 1;
					}),
				{ name: "TypeError" },
			);

			assert.strictEqual(run(soup, "<p>a</p>"), "<p>a</p>");
			assert.strictEqual(calls, 0);
		});
	}
});

const documentHandlers = [
	["onDoctype", "<!DOCTYPE html><p></p>"],
	["onComment", "<p><!--c--></p>"],
	["onDocumentEnd", "<p></p>"],
];

describe("StreamingSoup document handlers", () => {
	it("throws a TypeError when a document handler returns a promise", async () => {
		for (const [register, html] of documentHandlers) {
			const soup = new StreamingSoup();
			soup[register](async () => {
				await null;
				throw new Error("after the handler returned");
			});

			assert.throws(() => run(soup, html), {
				name: "TypeError",
				message: /synchronous/,
			});
			assert.throws(() => soup.end(), /failed/);
		}
		// An unhandled rejection would fail the test run here.
		await sleep(5);
	});

	it("throws what a document handler threw and fails the stream", () => {
		for (const [register, html] of documentHandlers) {
			const thrown = new RangeError(register);
			const soup = new StreamingSoup();
			soup[register](() => {
				throw thrown;
			});

			assert.throws(
				() => run(soup, html),
				(error) => error === thrown,
			);
			assert.throws(() => soup.end(), /failed/);
		}
	});

	it("refuses a comment or document end kept after its handler", () => {
		let comment;
		let end;
		const soup = new StreamingSoup();
		soup.onComment((value) => {
			comment = value;
		});
		soup.onDocumentEnd((value) => {
			end = value;
		});

		assert.strictEqual(run(soup, "<!--c-->"), "<!--c-->");

		for (const use of [
			() => comment.text(),
			() => comment.remove(),
			() => comment.replace("x"),
		]) {
			assert.throws(use, /comment can only be used inside its handler/);
		}
		assert.throws(
			() => end.append("x"),
			/document end can only be used inside its handler/,
		);
	});

	it("refuses a comment kept after its handler threw", () => {
		let comment;
		const soup = new StreamingSoup();
		soup.onComment((value) => {
			comment = value;
			throw new Error("boom");
		});

		assert.throws(() => run(soup, "<!--c-->"), /boom/);
		assert.throws(() => comment.text(), /inside its handler/);
	});

	it("leaves a kept doctype readable, which is a copy", () => {
		let doctype;
		const soup = new StreamingSoup();
		soup.onDoctype((value) => {
			doctype = value;
		});
		run(soup, "<!DOCTYPE html>");

		assert.strictEqual(doctype.name(), "html");
	});
});
