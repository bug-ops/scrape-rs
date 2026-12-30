/** Misuse, errors and edits of StreamingSoup (#372). */

const { describe, it } = require("node:test");
const assert = require("node:assert");
const { setTimeout: sleep } = require("node:timers/promises");

const { StreamingSoup } = require("..");

function run(soup, html) {
	return Buffer.concat([soup.write(Buffer.from(html)), soup.end()]).toString();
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
		for (const thrown of ["text", 5, null, undefined, { a: 1 }, new RangeError("r")]) {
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
		const errors = [];
		soup.onElement("p", () => {
			for (const call of [
				() => soup.write(Buffer.from("x")),
				() => soup.end(),
				() => soup.onElement("a", () => {}),
			]) {
				assert.throws(call, (error) => {
					errors.push(error.message);
					return true;
				});
			}
		});

		assert.strictEqual(run(soup, "<p></p>"), "<p></p>");
		assert.strictEqual(errors.length, 3);
		for (const message of errors) {
			assert.match(message, /while it processes a chunk/);
		}
	});

	it("lets a handler run another stream", () => {
		const outer = new StreamingSoup();
		let inner = "";
		outer.onElement("a", (el) => {
			const soup = new StreamingSoup();
			soup.onElement("b", (b) => b.setAttribute("x", "1"));
			inner = run(soup, "<b></b>");
			el.setAttribute("y", "2");
		});
		outer.onElement("i", (el) => el.remove());

		assert.strictEqual(run(outer, "<a></a><i>n</i>"), '<a y="2"></a>');
		assert.strictEqual(inner, '<b x="1"></b>');
	});

	it("rejects registration after the first write and use after the end", () => {
		const soup = new StreamingSoup();
		soup.write(Buffer.from("<p>"));
		assert.throws(() => soup.onText("p", () => {}), /before the first write/);
		soup.end();
		assert.throws(() => soup.write(Buffer.from("<p>")), /ended/);
		assert.throws(() => soup.end(), /ended/);
		assert.throws(() => soup.onText("p", () => {}), /ended/);
	});

	it("rejects a kept element", () => {
		const soup = new StreamingSoup();
		let kept;
		soup.onElement("p", (el) => {
			kept = el;
		});
		run(soup, "<p></p>");

		for (const call of [() => kept.tagName(), () => kept.remove(), () => kept.before("x")]) {
			assert.throws(call, /inside its handler/);
		}
	});

	it("checks its arguments and stays usable", () => {
		const soup = new StreamingSoup();
		for (const call of [
			() => soup.onElement("div[", () => {}),
			() => soup.onElement("p", 5),
			() => soup.onElement("p"),
			() => soup.onText("p", {}),
			() => soup.onText(5, () => {}),
			() => soup.write("<p>"),
			() => soup.write(),
			() => new StreamingSoup(5),
			() => new StreamingSoup({ maxMemory: -1 }),
			() => new StreamingSoup({ maxMemory: 2 ** 32 }),
			() => new StreamingSoup({ maxMemory: "1" }),
		]) {
			assert.throws(call, `${call}`);
		}
		assert.throws(() => soup.onElement("div[", () => {}), /div\[/);

		let seen = 0;
		soup.onElement("p", (el) => {
			seen += 1;
			assert.throws(() => el.setAttribute("a b", "v"), /attribute name/);
			assert.throws(() => el.before("x", 5));
		});
		assert.strictEqual(run(soup, "<p></p>"), "<p></p>");
		assert.strictEqual(seen, 1);
	});

	it("reads and edits an element", () => {
		const soup = new StreamingSoup();
		soup.onElement("div", (el) => {
			assert.deepStrictEqual(el.attributes(), [["id", "a&b"]]);
			assert.strictEqual(el.getAttribute("missing"), null);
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
		assert.throws(() => removing.write(Buffer.from("<ul><li>a<li>b</ul>")), /<li>/);

		const appending = new StreamingSoup();
		appending.onElement("p", (el) => el.append("x"));
		appending.write(Buffer.from("<p>a"));
		assert.throws(() => appending.end(), /<p>/);
	});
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

		for (const use of [() => comment.text(), () => comment.remove(), () => comment.replace("x")]) {
			assert.throws(use, /comment can only be used inside its handler/);
		}
		assert.throws(() => end.append("x"), /document end can only be used inside its handler/);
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
