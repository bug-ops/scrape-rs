/**
 * scrape-rs - High-performance HTML parsing library for browsers (WASM)
 *
 * Arguments are checked at run time: a value of the wrong type throws a `TypeError`.
 *
 * @module @fast-scrape/wasm
 */

/** A CSS selector compiled once for repeated matching. */
export declare class CompiledSelector {
	private constructor();

	/**
	 * Compile a CSS selector.
	 * @param selector - CSS selector string
	 * @returns The compiled selector
	 * @throws Error if the selector syntax is invalid
	 */
	static compile(selector: string): CompiledSelector;

	/** The selector string this was compiled from. */
	readonly source: string;
}

/**
 * Configuration options for HTML parsing.
 *
 * A setter throws a `TypeError` for a value of the wrong type, and `maxDepth` a `RangeError`
 * for a number that is not an integer from 0 to 4294967295.
 */
export declare class SoupConfig {
	constructor();

	/** Maximum nesting depth for DOM tree. Default: 512 */
	maxDepth: number;

	/** Enable strict parsing mode. Default: false */
	strictMode: boolean;

	/** Preserve whitespace-only text nodes. Default: false */
	preserveWhitespace: boolean;

	/** Include comment nodes in DOM. Default: false */
	includeComments: boolean;

	/** Maximum number of attributes on one tag of HTML input. Default: 1024 */
	maxAttributes: number;

	/** Nodes an HTML parse may create beyond what the input accounts for. Default: 100000 */
	maxExtraNodes: number;
}

/** How `getText` joins the pieces of text. */
export interface TextOptions {
	/** Text put between two pieces. Default: "" */
	separator?: string;

	/** Trim each piece and skip the empty ones. Default: false */
	strip?: boolean;
}

/** Hints for `Soup.fromBytes`. A label that names no encoding is ignored. */
export interface DecodeOptions {
	/**
	 * Label from the transport, such as the charset of a `Content-Type` header. It wins over a
	 * `meta` declaration and loses to a byte order mark.
	 */
	encoding?: string;

	/**
	 * Encoding used when nothing declares one. Default: UTF-8 if the input is valid UTF-8,
	 * windows-1252 otherwise
	 */
	fallback?: string;
}

/** How a document given as bytes was decoded. */
export interface EncodingReport {
	/** Name of the encoding in the WHATWG Encoding Standard, such as `windows-1251`. */
	name: string;

	/** The rule that chose the encoding. */
	source: "bom" | "caller" | "meta" | "fallback";

	/** Whether malformed input was replaced with U+FFFD. */
	hadReplacements: boolean;
}

/** Options of a `StreamingSoup`. */
export interface StreamingOptions {
	/**
	 * Limit of the memory the parser holds, in bytes, 0 to 4294967295. A limit below about 4 KiB
	 * can be too small even for a short document. Default: 67108864
	 */
	maxMemory?: number;

	/**
	 * Label of the encoding of the input, such as the charset of a `Content-Type` header. A byte
	 * order mark wins over it, and it wins over a `meta` declaration. A label that names no
	 * encoding is ignored
	 */
	encoding?: string;

	/**
	 * At the memory limit, copy the rest of the input to the output unchanged instead of
	 * failing. No handler runs on the rest except `onPassThrough`, so do not use it with
	 * handlers that remove unsafe content. Default: false
	 */
	passThroughOnMemoryLimit?: boolean;
}

/** How new content is read. */
export interface ContentOptions {
	/** Insert the content as HTML instead of escaping it. Default: false */
	html?: boolean;
}

/**
 * The element a handler of `StreamingSoup.onElement` receives.
 *
 * Its edits are applied when the handler returns; reads reflect earlier edits. Every method
 * throws once the handler has returned.
 *
 * # Elements without an end tag
 *
 * The stream does not infer optional end tags. A non-void element written without its own, such
 * as `<p>x` or an `<li>` followed by the next one, stays open until the end tag of an enclosing
 * element closes it or the input ends. Everything up to there counts as its content, so
 * `setInnerContent`, `replace` and `remove` drop the following siblings too.
 *
 * Nothing tells the caller that this happened, and edits of the end of the element behave as
 * follows:
 *
 * - at the end of the input, `append` and `after` content is lost;
 * - at an enclosing end tag, `append` content is written before that tag and `after` content
 *   behind it, and `replace`, `remove` and `removeAndKeepContent` delete that tag;
 * - one end tag makes these changes for one element only: the outermost one it closes, its own
 *   element included, that was edited with `append`, `after`, `replace`, `remove` or
 *   `removeAndKeepContent`. Those of the elements inside it are dropped. Other edits of an
 *   outer element, such as `setAttribute`, `prepend` or `setInnerContent`, do not count.
 *
 * `before` and `prepend` are not affected. Void elements such as `<br>` and
 * `<img>` have no content, so none of this applies to them.
 */
export declare class StreamingElement {
	private constructor();

	/** Get the tag name. */
	tagName(): string;

	/** Check if the element has an attribute. */
	hasAttribute(name: string): boolean;

	/** Get an attribute value with character references decoded. */
	getAttribute(name: string): string | undefined;

	/** Get all attributes as `[name, value]` pairs. */
	attributes(): [string, string][];

	/**
	 * Set an attribute; the value is plain text and is escaped in the output.
	 * @throws Error if the name is invalid
	 */
	setAttribute(name: string, value: string): void;

	/** Remove an attribute, if it exists. */
	removeAttribute(name: string): void;

	/** Insert content before the element. */
	before(content: string, options?: ContentOptions | null): void;

	/**
	 * Insert content after the element.
	 *
	 * See the class notes on elements without an end tag.
	 */
	after(content: string, options?: ContentOptions | null): void;

	/** Insert content as the first child of the element. */
	prepend(content: string, options?: ContentOptions | null): void;

	/**
	 * Insert content as the last child of the element.
	 *
	 * See the class notes on elements without an end tag.
	 */
	append(content: string, options?: ContentOptions | null): void;

	/**
	 * Replace the children of the element.
	 *
	 * See the class notes on elements without an end tag.
	 */
	setInnerContent(content: string, options?: ContentOptions | null): void;

	/**
	 * Replace the element with the content.
	 *
	 * See the class notes on elements without an end tag.
	 */
	replace(content: string, options?: ContentOptions | null): void;

	/**
	 * Remove the element and its content.
	 *
	 * See the class notes on elements without an end tag.
	 */
	remove(): void;

	/**
	 * Remove the element but keep its content.
	 *
	 * See the class notes on elements without an end tag.
	 */
	removeAndKeepContent(): void;
}

/** The doctype declaration a handler of `StreamingSoup.onDoctype` receives. */
export declare class StreamingDoctype {
	private constructor();

	/** Get the name, lowercased. */
	name(): string | undefined;

	/** Get the public identifier. */
	publicId(): string | undefined;

	/** Get the system identifier. */
	systemId(): string | undefined;
}

/**
 * The comment a handler of `StreamingSoup.onComment` receives.
 *
 * Its edits are applied when the handler returns. Every method throws once the handler has
 * returned.
 */
export declare class StreamingComment {
	private constructor();

	/** Get the text between `<!--` and `-->`, as written in the source. */
	text(): string;

	/** Remove the comment from the output. */
	remove(): void;

	/** Replace the whole comment, delimiters included. */
	replace(content: string, options?: ContentOptions | null): void;
}

/**
 * The end of the document, as a handler of `StreamingSoup.onDocumentEnd` receives it.
 *
 * Every method throws once the handler has returned.
 */
export declare class StreamingDocumentEnd {
	private constructor();

	/** Append content after everything the input produced. */
	append(content: string, options?: ContentOptions | null): void;
}

/**
 * The end tag a handler of `StreamingSoup.onEndTag` receives.
 *
 * Its edits are applied when the handler returns. Every method throws once the handler has
 * returned.
 */
export declare class StreamingEndTag {
	private constructor();

	/** Get the tag name, lowercased. */
	tagName(): string;

	/** Insert content before the end tag. */
	before(content: string, options?: ContentOptions | null): void;

	/** Insert content after the end tag. */
	after(content: string, options?: ContentOptions | null): void;
}

/**
 * The switch to pass-through, as a handler of `StreamingSoup.onPassThrough` receives it.
 *
 * Every method throws once the handler has returned.
 */
export declare class StreamingPassThrough {
	private constructor();

	/**
	 * Write content before the first unchanged byte.
	 *
	 * The switch can fall inside a comment, a tag or raw text such as a script, so appended
	 * content is not guaranteed to be read as markup, and a marker such as `<!-- cut -->` can end
	 * a comment early and expose its content. To be certain, use the handler only as a signal and
	 * append nothing.
	 *
	 * Never append untrusted data: escaping does not make it safe there, and inside a script even
	 * escaped text runs as code.
	 */
	append(content: string, options?: ContentOptions | null): void;
}

/**
 * Parses and rewrites HTML chunk by chunk without building a document.
 *
 * Register the handlers, write the chunks, then call `end`. The bytes that `write` and `end`
 * return, put together, are the rewritten document. A handler that throws ends the stream, and
 * `write` or `end` throws what the handler threw.
 *
 * Selectors are matched from the start tag alone, so combinators and pseudo-classes that depend
 * on other elements, such as `:first-child`, are rejected. Character references in attribute
 * values are decoded before the comparison. Text arrives undecoded.
 */
export declare class StreamingSoup {
	/**
	 * Create a stream.
	 * @param options - Optional memory limit and encoding
	 */
	constructor(options?: StreamingOptions | null);

	/**
	 * Whether the memory limit was reached and input is copied to the output unchanged. Inside a
	 * handler, the value from before the current call.
	 */
	readonly passedThrough: boolean;

	/**
	 * Call `handler` for every element that matches the selector.
	 * @param selector - CSS selector, matched from the start tag alone; combinators and
	 *   pseudo-classes that depend on other elements, such as `:first-child`, are rejected
	 * @param handler - Called with the element, which can be used only until it returns; it must
	 *   be synchronous, and a promise it returns makes `write` or `end` throw a `TypeError`
	 * @throws Error if the selector is rejected or a chunk has been written already
	 */
	onElement(selector: string, handler: (el: StreamingElement) => void): void;

	/**
	 * Call `handler` with the text inside elements that match the selector, in pieces.
	 * @param selector - CSS selector
	 * @param handler - Synchronous; called with each piece, as written in the source
	 * @throws Error if the selector is rejected or a chunk has been written already
	 */
	onText(selector: string, handler: (text: string) => void): void;

	/**
	 * Call `handler` at the end tag of every element that matches the selector. Void and
	 * implicitly closed elements have no end tag.
	 * @param selector - CSS selector, as for `onElement`
	 * @param handler - Synchronous; the end tag can be used only until it returns
	 * @throws Error if the selector is rejected or a chunk has been written already
	 */
	onEndTag(selector: string, handler: (end: StreamingEndTag) => void): void;

	/**
	 * Call `handler` once, inside the `write` or `end` at which the memory limit makes the stream
	 * pass through; only with `passThroughOnMemoryLimit`.
	 *
	 * The switch can fall inside a comment, a tag or raw text such as a script, so appended
	 * content is not guaranteed to be read as markup, and a marker such as `<!-- cut -->` can end
	 * a comment early and expose its content. To be certain, use the handler only as a signal and
	 * append nothing.
	 * @param handler - Synchronous; the switch can be used only until it returns
	 * @throws Error if a chunk has been written already
	 */
	onPassThrough(handler: (pass: StreamingPassThrough) => void): void;

	/**
	 * Call `handler` for the doctype declaration.
	 * @param handler - Synchronous
	 * @throws Error if a chunk has been written already
	 */
	onDoctype(handler: (doctype: StreamingDoctype) => void): void;

	/**
	 * Call `handler` for every comment of the document.
	 * @param handler - Synchronous; the comment can be used only until it returns
	 * @throws Error if a chunk has been written already
	 */
	onComment(handler: (comment: StreamingComment) => void): void;

	/**
	 * Call `handler` once, inside `end`, where content can be appended. It does not run if the
	 * stream passed the input through.
	 * @param handler - Synchronous
	 * @throws Error if a chunk has been written already
	 */
	onDocumentEnd(handler: (end: StreamingDocumentEnd) => void): void;

	/**
	 * Process a chunk of the document.
	 * @param chunk - Bytes of the document; tags and text may be split between chunks
	 * @returns The rewritten output that is available so far
	 * @throws What a handler threw, or an Error if the memory limit is exceeded or the stream
	 *   cannot be used
	 */
	write(chunk: Uint8Array): Uint8Array;

	/**
	 * Process the rest of the input and close the stream.
	 * @returns The rest of the rewritten output
	 * @throws As `write`
	 */
	end(): Uint8Array;
}

/** An HTML element in the DOM tree. */
export declare class Tag {
	/** Returns the tag name (e.g., 'div', 'span'). */
	readonly name: string | undefined;

	/** Returns the text content of this element and all descendants. */
	readonly text: string;

	/**
	 * Get the text of this element with a separator and per-piece stripping.
	 * @param options - Without them the result equals `text`
	 */
	getText(options?: TextOptions | null): string;

	/** Returns the inner HTML content (excluding this element's tags). */
	readonly innerHTML: string;

	/** Returns the outer HTML (including this element's tags). */
	readonly outerHTML: string;

	/**
	 * Get an attribute value by name.
	 * @param name - The attribute name
	 * @returns The attribute value, or undefined if not present
	 */
	get(name: string): string | undefined;

	/**
	 * Get an attribute value by name (alias for get).
	 * @param name - The attribute name
	 * @returns The attribute value, or undefined if not present
	 */
	attr(name: string): string | undefined;

	/**
	 * Check if the element has an attribute.
	 * @param name - The attribute name
	 * @returns True if the attribute exists
	 */
	hasAttr(name: string): boolean;

	/** Get all attributes as an object. */
	readonly attrs: Record<string, string>;

	/**
	 * Check if the element has a specific class.
	 * @param className - The class name to check
	 * @returns True if the element has the class
	 */
	hasClass(className: string): boolean;

	/** Get all classes as an array. */
	readonly classes: string[];

	/** Get the parent element. */
	readonly parent: Tag | undefined;

	/** Get all direct child elements. */
	readonly children: Tag[];

	/** Get the next sibling element. */
	readonly nextSibling: Tag | undefined;

	/** Get the previous sibling element. */
	readonly prevSibling: Tag | undefined;

	/** Get all descendant elements. */
	readonly descendants: Tag[];

	/**
	 * Find the first descendant matching a CSS selector.
	 * @param selector - CSS selector string
	 * @returns The first matching Tag, or undefined if not found
	 * @throws Error if the selector syntax is invalid
	 */
	find(selector: string): Tag | undefined;

	/**
	 * Find all descendants matching a CSS selector.
	 * @param selector - CSS selector string
	 * @returns Array of matching Tag instances
	 * @throws Error if the selector syntax is invalid
	 */
	findAll(selector: string): Tag[];

	/**
	 * Find all descendants matching a CSS selector (alias for findAll).
	 * @param selector - CSS selector string
	 * @returns Array of matching Tag instances
	 * @throws Error if the selector syntax is invalid
	 */
	select(selector: string): Tag[];

	/** Get all ancestor elements, from the parent toward the root. */
	readonly parents: Tag[];

	/** Alias for `parents`. */
	readonly ancestors: Tag[];

	/**
	 * Find the nearest ancestor matching a CSS selector.
	 * @param selector - CSS selector string
	 * @returns The nearest matching ancestor, or undefined if not found
	 * @throws Error if the selector syntax is invalid
	 */
	closest(selector: string): Tag | undefined;

	/**
	 * Check whether this element matches a CSS selector, matched against the whole document.
	 * `:scope` is this element.
	 * @param selector - CSS selector string
	 * @throws Error if the selector syntax is invalid
	 */
	matches(selector: string): boolean;

	/**
	 * Check whether this element matches a compiled selector.
	 * @param selector - Compiled selector
	 */
	matchesCompiled(selector: CompiledSelector): boolean;

	/** Get all following sibling elements. */
	readonly nextSiblings: Tag[];

	/** Get all preceding sibling elements, nearest first. */
	readonly prevSiblings: Tag[];

	/** Get all sibling elements, excluding this one. */
	readonly siblings: Tag[];

	/** Get the text of all descendant text nodes, in document order. */
	readonly textNodes: string[];

	/**
	 * Get the direct children with a tag name, ignoring ASCII case.
	 * @param name - The tag name
	 */
	childrenByName(name: string): Tag[];

	/**
	 * Get the direct children that have a class.
	 * @param className - The class name
	 */
	childrenByClass(className: string): Tag[];

	/**
	 * Find the first descendant matching a compiled selector.
	 * @param selector - Compiled selector
	 */
	findCompiled(selector: CompiledSelector): Tag | undefined;

	/**
	 * Find all descendants matching a compiled selector.
	 * @param selector - Compiled selector
	 */
	selectCompiled(selector: CompiledSelector): Tag[];

	/**
	 * Get the text of every descendant matching a CSS selector.
	 * @param selector - CSS selector string
	 * @throws Error if the selector syntax is invalid
	 */
	selectText(selector: string): string[];

	/**
	 * Get an attribute of every descendant matching a CSS selector.
	 * @param selector - CSS selector string
	 * @param attr - Attribute name
	 * @returns One entry per match, undefined where the attribute is absent
	 * @throws Error if the selector syntax is invalid
	 */
	selectAttr(selector: string, attr: string): (string | undefined)[];

	/** Get the number of direct child elements. */
	readonly length: number;

	/**
	 * Check whether another tag refers to the same element of the same parsed document.
	 * Every lookup returns a new object, so `===` cannot answer this.
	 * @param other - The tag to compare with
	 */
	equals(other: Tag): boolean;
}

/** A parsed HTML document. */
export declare class Soup {
	/**
	 * Parses an HTML string into a Soup document.
	 * @param html - The HTML string to parse
	 * @param config - Optional configuration options
	 * @throws Error if `maxDepth`, `maxAttributes` or `maxExtraNodes` is exceeded, or in strict mode on
	 *   malformed HTML
	 */
	constructor(html: string, config?: SoupConfig | null);

	/**
	 * Parses HTML from bytes, detecting their encoding: byte order mark, `options.encoding`,
	 * `meta` declaration in the first 1024 bytes, then `options.fallback`.
	 * @param data - Bytes of the document
	 * @param options - Optional decoding hints
	 * @param config - Optional configuration options
	 * @throws Error if `maxDepth`, `maxAttributes` or `maxExtraNodes` is exceeded, or in strict mode on
	 *   malformed HTML
	 */
	static fromBytes(
		data: Uint8Array,
		options?: DecodeOptions | null,
		config?: SoupConfig | null,
	): Soup;

	/**
	 * Parses an HTML fragment from bytes, detecting their encoding as `fromBytes` does.
	 * @param data - Bytes of the fragment
	 * @param options - Optional decoding hints
	 * @param context - Element the fragment is parsed inside, `body` by default
	 * @param config - Optional configuration options
	 * @throws Error if `maxDepth`, `maxAttributes` or `maxExtraNodes` is exceeded, or in strict mode on
	 *   malformed HTML
	 */
	static parseFragmentBytes(
		data: Uint8Array,
		options?: DecodeOptions | null,
		context?: string | null,
		config?: SoupConfig | null,
	): Soup;

	/**
	 * Parses an XML document; names and their case are kept as written.
	 * @param xml - XML string to parse
	 * @param config - Optional configuration options; in strict mode malformed input is an error,
	 *   otherwise the parser recovers
	 * @throws Error if `maxDepth` is exceeded, or in strict mode on malformed input
	 */
	static parseXml(xml: string, config?: SoupConfig | null): Soup;

	/** How the document was decoded; null unless it was parsed from bytes. */
	readonly encoding: EncodingReport | null;

	/**
	 * Get the text of the document with a separator and per-piece stripping.
	 * @param options - Without them the result equals `text`
	 */
	getText(options?: TextOptions | null): string;

	/**
	 * Parse an HTML fragment without the html and body wrappers.
	 * @param html - The fragment
	 * @param context - Element the fragment is parsed inside, `body` by default
	 * @param config - Optional configuration options
	 * @throws Error if `maxDepth`, `maxAttributes` or `maxExtraNodes` is exceeded, or in strict mode on
	 *   malformed HTML
	 */
	static parseFragment(
		html: string,
		context?: string | null,
		config?: SoupConfig | null,
	): Soup;

	/**
	 * Find the first element matching a compiled selector.
	 * @param selector - Compiled selector
	 */
	findCompiled(selector: CompiledSelector): Tag | undefined;

	/**
	 * Find all elements matching a compiled selector.
	 * @param selector - Compiled selector
	 */
	selectCompiled(selector: CompiledSelector): Tag[];

	/**
	 * Get the text of every element matching a CSS selector.
	 * @param selector - CSS selector string
	 * @throws Error if the selector syntax is invalid
	 */
	selectText(selector: string): string[];

	/**
	 * Get an attribute of every element matching a CSS selector.
	 * @param selector - CSS selector string
	 * @param attr - Attribute name
	 * @returns One entry per match, undefined where the attribute is absent
	 * @throws Error if the selector syntax is invalid
	 */
	selectAttr(selector: string, attr: string): (string | undefined)[];

	/**
	 * Find the first element matching a CSS selector.
	 * @param selector - CSS selector string
	 * @returns The first matching Tag, or undefined if not found
	 * @throws Error if the selector syntax is invalid
	 */
	find(selector: string): Tag | undefined;

	/**
	 * Find all elements matching a CSS selector.
	 * @param selector - CSS selector string
	 * @returns Array of matching Tag instances
	 * @throws Error if the selector syntax is invalid
	 */
	findAll(selector: string): Tag[];

	/**
	 * Find all elements matching a CSS selector (alias for findAll).
	 * @param selector - CSS selector string
	 * @returns Array of matching Tag instances
	 * @throws Error if the selector syntax is invalid
	 */
	select(selector: string): Tag[];

	/** Get the root element of the document. */
	readonly root: Tag | undefined;

	/** Get the document title. */
	readonly title: string | undefined;

	/** Get the text content of the entire document. */
	readonly text: string;

	/**
	 * Get the HTML representation of the document.
	 * @returns The document as an HTML string
	 */
	toHtml(): string;

	/** Get the number of nodes in the document. */
	readonly length: number;
}

/**
 * Parse multiple HTML documents.
 *
 * Note: WASM does not support threads, so this processes documents sequentially.
 * For parallel processing in browsers, use Web Workers with separate WASM instances.
 *
 * @param documents - Array of HTML strings to parse
 * @param config - Optional configuration options
 * @returns Array of Soup documents
 * @throws TypeError unless `documents` is an array of strings
 * @throws Error naming the index of the first document that fails to parse
 *
 * @example
 * ```javascript
 * const soups = parseBatch(['<div>A</div>', '<div>B</div>']);
 * console.log(soups.length); // 2
 * ```
 */
export declare function parseBatch(
	documents: string[],
	config?: SoupConfig | null,
): Soup[];

/**
 * Decode and parse multiple HTML documents given as bytes, sequentially as `parseBatch`.
 * @param documents - Array of documents, each as bytes
 * @param options - Optional decoding hints, applied to every document as by `Soup.fromBytes`
 * @param config - Optional configuration options
 * @returns Array of Soup documents; each `encoding` says how its bytes were decoded
 * @throws TypeError unless `documents` is an array of `Uint8Array`
 * @throws Error naming the index of the first document that fails to parse
 */
export declare function parseBatchBytes(
	documents: Uint8Array[],
	options?: DecodeOptions | null,
	config?: SoupConfig | null,
): Soup[];

/**
 * Get the library version.
 * @returns Version string (e.g., "0.1.0")
 */
export declare function version(): string;

/** Install the panic hook. Runs by itself when the module is initialized. */
export declare function init(): void;

/**
 * Load and initialize the WASM module.
 * Must be called before using any other function.
 *
 * @example
 * ```javascript
 * import initWasm, { Soup } from '@fast-scrape/wasm';
 *
 * await initWasm();
 * const soup = new Soup('<div>Hello</div>');
 * ```
 */
export default function initWasm(): Promise<void>;
