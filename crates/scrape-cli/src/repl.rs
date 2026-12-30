//! Interactive REPL mode for the CLI.

use std::{
    fmt::Display,
    io::{self, BufRead, Write},
};

use rustyline::{DefaultEditor, error::ReadlineError};
use scrape_core::{Soup, Tag, query::explain};

#[cfg(feature = "url")]
use crate::fetch::{FetchConfig, fetch_url};
use crate::input::Markup;

/// Most element lines `:tree` prints.
const TREE_LINES: usize = 100;

/// Whether the session goes on after a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    Quit,
}

/// REPL state.
pub struct Repl {
    soup: Option<Soup>,
    history: Vec<String>,
    /// What `:load`, `:url` and the starting document are parsed as.
    markup: Markup,
    #[cfg(feature = "url")]
    fetch: FetchConfig,
}

impl Repl {
    /// Creates a new REPL instance.
    #[must_use]
    pub fn new() -> Self {
        Self {
            soup: None,
            history: Vec::new(),
            markup: Markup::Html,
            #[cfg(feature = "url")]
            fetch: FetchConfig::default(),
        }
    }

    /// Replaces the markup language documents are parsed as, HTML by default.
    #[must_use]
    pub const fn with_markup(mut self, markup: Markup) -> Self {
        self.markup = markup;
        self
    }

    /// Replaces the limits `:url` fetches under.
    #[cfg(feature = "url")]
    #[must_use]
    pub fn with_fetch_config(mut self, fetch: FetchConfig) -> Self {
        self.fetch = fetch;
        self
    }

    /// Makes `soup` the current document.
    pub fn set_document(&mut self, soup: Soup) {
        self.soup = Some(soup);
    }

    /// Loads a document into the REPL.
    ///
    /// A document that exceeds the parser limits is reported on `out` and the old one is kept.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if writing the confirmation fails.
    pub fn load(&mut self, text: &str, out: &mut impl Write) -> io::Result<()> {
        let parsed = self.markup.parse(text);
        self.adopt(parsed, text.len(), out)
    }

    /// Takes over a document parsed from `bytes` bytes, or reports why there is none.
    fn adopt<E: Display>(
        &mut self,
        parsed: Result<Soup, E>,
        bytes: usize,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let language = self.markup.name();
        match parsed {
            Ok(soup) => {
                self.set_document(soup);
                writeln!(out, "Loaded {bytes} bytes of {language}")
            }
            Err(e) => writeln!(out, "Error parsing {language}: {e}"),
        }
    }

    /// Reads commands from `input` until `:quit` or end of input, answering on `out`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if reading `input` or writing `out` fails.
    pub fn run<R: BufRead, W: Write>(&mut self, input: R, out: &mut W) -> io::Result<()> {
        print_banner(out)?;

        let mut lines = input.lines();
        loop {
            write!(out, "> ")?;
            out.flush()?;

            let Some(line) = lines.next().transpose()? else { break };
            if self.submit(&line, out)? == Flow::Quit {
                break;
            }
        }

        out.flush()
    }

    /// Like [`run`](Self::run), but with line editing and recall of the lines of this session.
    ///
    /// The lines are read from the terminal; nothing is written to disk. Ctrl-C drops the line
    /// being edited and Ctrl-D ends the session.
    ///
    /// # Errors
    ///
    /// Returns a [`ReadlineError`] if the terminal cannot be read or writing `out` fails.
    pub fn run_terminal(&mut self, out: &mut impl Write) -> Result<(), ReadlineError> {
        let mut editor = DefaultEditor::new()?;
        print_banner(out)?;

        loop {
            out.flush()?;
            match editor.readline("> ") {
                Ok(entry) => {
                    for line in entry.lines() {
                        editor.add_history_entry(line)?;
                    }
                    if self.submit(&entry, out)? == Flow::Quit {
                        break;
                    }
                }
                Err(ReadlineError::Interrupted) => {}
                Err(ReadlineError::Eof) => break,
                Err(e) => return Err(e),
            }
        }

        out.flush()?;
        Ok(())
    }

    /// Runs an entry, which holds several lines after a paste, until one of them quits.
    fn submit(&mut self, entry: &str, out: &mut impl Write) -> io::Result<Flow> {
        for line in entry.lines() {
            if self.submit_line(line, out)? == Flow::Quit {
                return Ok(Flow::Quit);
            }
        }
        Ok(Flow::Continue)
    }

    /// Runs one line: a command, or else a selector.
    fn submit_line(&mut self, line: &str, out: &mut impl Write) -> io::Result<Flow> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(Flow::Continue);
        }

        self.history.push(line.to_string());

        if line.starts_with(':') {
            return self.handle_command(line, out);
        }
        self.execute_selector(line, out)?;
        Ok(Flow::Continue)
    }

    fn handle_command(&mut self, line: &str, out: &mut impl Write) -> io::Result<Flow> {
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));

        match cmd {
            ":quit" | ":q" => return Ok(Flow::Quit),
            ":help" | ":h" => print_help(out)?,
            ":history" => self.print_history(out)?,
            ":load" => self.cmd_load(arg, out)?,
            ":url" => self.cmd_url(arg, out)?,
            ":explain" => cmd_explain(arg, out)?,
            ":count" => self.cmd_count(arg, out)?,
            ":tree" => self.cmd_tree(out)?,
            _ => writeln!(out, "Unknown command: {cmd}. Type :help for available commands.")?,
        }
        Ok(Flow::Continue)
    }

    fn print_history(&self, out: &mut impl Write) -> io::Result<()> {
        for (i, cmd) in self.history.iter().enumerate() {
            writeln!(out, "{:4}: {}", i + 1, cmd)?;
        }
        Ok(())
    }

    fn cmd_load(&mut self, path: &str, out: &mut impl Write) -> io::Result<()> {
        if path.is_empty() {
            return writeln!(out, "Usage: :load <file>");
        }
        match std::fs::read_to_string(path) {
            Ok(html) => self.load(&html, out),
            Err(e) => writeln!(out, "Error loading file: {e}"),
        }
    }

    #[cfg(feature = "url")]
    fn cmd_url(&mut self, url: &str, out: &mut impl Write) -> io::Result<()> {
        if url.is_empty() {
            return writeln!(out, "Usage: :url <url>");
        }
        match fetch_url(url, &self.fetch) {
            Ok(page) => {
                let parsed = self.markup.parse_page(&page, None);
                self.adopt(parsed, page.body.len(), out)
            }
            Err(e) => writeln!(out, "Error fetching URL: {e}"),
        }
    }

    #[cfg(not(feature = "url"))]
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        reason = "same signature as the `url` build"
    )]
    fn cmd_url(&mut self, _url: &str, out: &mut impl Write) -> io::Result<()> {
        writeln!(out, "URL support not available. Compile with --features url")
    }

    /// The loaded document; says so on `out` when there is none.
    fn loaded(&self, out: &mut impl Write) -> io::Result<Option<&Soup>> {
        if self.soup.is_none() {
            let commands = if cfg!(feature = "url") { ":load or :url" } else { ":load" };
            writeln!(out, "No HTML loaded. Use {commands} first.")?;
        }
        Ok(self.soup.as_ref())
    }

    fn cmd_count(&self, selector: &str, out: &mut impl Write) -> io::Result<()> {
        let Some(soup) = self.loaded(out)? else { return Ok(()) };
        if selector.is_empty() {
            return writeln!(out, "Usage: :count <selector>");
        }
        match soup.find_all(selector) {
            Ok(tags) => writeln!(out, "{} matches", tags.len()),
            Err(e) => writeln!(out, "Error: {e}"),
        }
    }

    fn cmd_tree(&self, out: &mut impl Write) -> io::Result<()> {
        let Some(soup) = self.loaded(out)? else { return Ok(()) };

        // An explicit stack keeps deep documents off the call stack.
        let mut pending: Vec<(Tag<'_>, usize)> =
            soup.root().map(|root| (root, 0)).into_iter().collect();
        let mut elements = 0_usize;
        while let Some((tag, depth)) = pending.pop() {
            elements += 1;
            if elements <= TREE_LINES {
                writeln!(out, "{:indent$}{}", "", label(&tag), indent = depth * 2)?;
            }
            let first_child = pending.len();
            pending.extend(tag.children().map(|child| (child, depth + 1)));
            pending[first_child..].reverse();
        }

        if elements > TREE_LINES {
            writeln!(out, "... {} more elements", elements - TREE_LINES)?;
        }
        Ok(())
    }

    fn execute_selector(&self, selector: &str, out: &mut impl Write) -> io::Result<()> {
        let Some(soup) = self.loaded(out)? else { return Ok(()) };

        match soup.find_all(selector) {
            Ok(tags) if tags.is_empty() => writeln!(out, "No matches found."),
            Ok(tags) => {
                for (i, tag) in tags.iter().enumerate().take(10) {
                    let name = tag.name().unwrap_or("?");
                    writeln!(
                        out,
                        "[{}] <{}> {}",
                        i + 1,
                        name,
                        truncate(one_line(&tag.text()), 60)
                    )?;
                }
                if tags.len() > 10 {
                    writeln!(out, "... and {} more", tags.len() - 10)?;
                }
                Ok(())
            }
            Err(e) => writeln!(out, "Error: {e}"),
        }
    }
}

impl Default for Repl {
    fn default() -> Self {
        Self::new()
    }
}

fn print_banner(out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "scrape-rs interactive mode")?;
    writeln!(out, "Type :help for the list of commands.")?;
    writeln!(out)
}

fn print_help(out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "Commands:
  :load <file>      Load HTML from file"
    )?;
    #[cfg(feature = "url")]
    writeln!(out, "  :url <url>        Fetch and load HTML from URL")?;
    writeln!(
        out,
        "  :explain <sel>    Explain a CSS selector
  :count <sel>      Count matches for selector
  :tree             Show DOM tree structure
  :history          Show command history
  :help, :h         Show this help
  :quit, :q         Exit

Or enter a CSS selector directly to find matching elements."
    )
}

fn cmd_explain(selector: &str, out: &mut impl Write) -> io::Result<()> {
    if selector.is_empty() {
        return writeln!(out, "Usage: :explain <selector>");
    }
    match explain(selector) {
        Ok(explanation) => writeln!(out, "{}", explanation.format()),
        Err(e) => writeln!(out, "Error: {e}"),
    }
}

/// An element as `name#id.class`.
fn label(tag: &Tag<'_>) -> String {
    let mut label = tag.name().unwrap_or("?").to_string();
    if let Some(id) = tag.get("id") {
        label.push('#');
        label.push_str(id);
    }
    for class in tag.classes() {
        label.push('.');
        label.push_str(class);
    }
    label
}

/// `s` with each run of whitespace as one space and none at either end.
fn one_line(s: &str) -> String {
    let mut line = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    line
}

fn truncate(s: String, max_len: usize) -> String {
    if s.len() <= max_len {
        s
    } else {
        let boundary = s.floor_char_boundary(max_len.saturating_sub(3));
        format!("{}...", &s[..boundary])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::{Controls, Notation, TerminalWriter};

    #[test]
    fn test_repl_creation() {
        let repl = Repl::new();
        assert!(repl.soup.is_none());
        assert_eq!(repl.history.len(), 0);
    }

    #[test]
    fn test_repl_load() {
        let mut repl = Repl::new();
        repl.load("<div>test</div>", &mut io::sink()).unwrap();
        assert!(repl.soup.is_some());
    }

    #[test]
    fn test_truncate() {
        assert_eq!(truncate("short".into(), 10), "short");
        assert_eq!(truncate("this is a very long string".into(), 10), "this is...");
    }

    #[test]
    fn test_truncate_edge_cases() {
        assert_eq!(truncate(String::new(), 10), "");
        assert_eq!(truncate("exact".into(), 5), "exact");
        assert_eq!(truncate("one more".into(), 8), "one more");
        assert_eq!(truncate("needs truncation".into(), 8), "needs...");
    }

    #[test]
    fn test_truncate_with_unicode() {
        assert_eq!(truncate("🚀 emoji".into(), 20), "🚀 emoji");

        // Test with long unicode string - note that truncate uses byte indexing
        // which can panic on multi-byte chars, but for typical usage it's acceptable
        let long_text = "Unicode: 你好世界 ".repeat(10);
        let truncated = truncate(long_text, 30);
        assert!(truncated.ends_with("...") || truncated.len() <= 30);
    }

    #[test]
    fn test_repl_load_empty_html() {
        let mut repl = Repl::new();
        repl.load("", &mut io::sink()).unwrap();
        assert!(repl.soup.is_some());
    }

    #[test]
    fn test_repl_load_malformed_html() {
        let mut repl = Repl::new();
        let malformed = "<div><p>Unclosed tags<span>";
        repl.load(malformed, &mut io::sink()).unwrap();
        assert!(repl.soup.is_some());
    }

    #[test]
    fn test_repl_default_trait() {
        let repl = Repl::default();
        assert!(repl.soup.is_none());
        assert_eq!(repl.history.len(), 0);
    }

    fn session(input: &str) -> String {
        let mut out = Vec::new();
        Repl::new().run(input.as_bytes(), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn test_run_reads_until_quit() {
        let out = session(":tree\n:history\n:quit\n:help\n");

        assert!(out.contains("No HTML loaded"));
        assert!(out.contains("2: :history"));
        assert!(!out.contains("Commands:\n"));
    }

    #[test]
    fn test_run_stops_at_end_of_input() {
        assert!(session(":unknown").contains("Unknown command: :unknown"));
    }

    fn loaded_session(html: &str, input: &str) -> String {
        let mut repl = Repl::new();
        repl.load(html, &mut io::sink()).unwrap();
        let mut out = Vec::new();
        repl.run(input.as_bytes(), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn test_pasted_block_runs_line_by_line() {
        let mut repl = Repl::new();
        repl.load("<p>x</p>", &mut io::sink()).unwrap();
        let mut out = Vec::new();

        let flow = repl.submit("p\n\n:count p\n:quit\n:tree", &mut out).unwrap();

        assert_eq!(flow, Flow::Quit);
        assert_eq!(String::from_utf8(out).unwrap(), "[1] <p> x\n1 matches\n");
        assert_eq!(repl.history, ["p", ":count p", ":quit"]);
    }

    #[test]
    fn test_help_lists_the_commands() {
        for command in [":help", ":h"] {
            assert!(session(command).contains("  :count <sel>      Count matches for selector"));
        }
    }

    #[test]
    fn test_history_numbers_the_entered_lines() {
        assert!(session("p\n\n:history").contains("   1: p\n   2: :history\n"));
    }

    #[test]
    fn test_commands_without_argument_print_usage() {
        let out = loaded_session("<p>x</p>", ":load\n:url\n:explain\n:count");

        for usage in [":load <file>", ":url <url>", ":explain <selector>", ":count <selector>"] {
            #[cfg(not(feature = "url"))]
            if usage.starts_with(":url") {
                continue;
            }
            assert!(out.contains(&format!("Usage: {usage}")), "{usage}");
        }
    }

    #[test]
    fn test_count_explain_and_their_errors() {
        let out = loaded_session("<p>1</p><p>2</p>", ":count p\n:explain p\n:count [[[");

        assert!(out.contains("2 matches"));
        assert!(out.contains("Selector: p"));
        assert!(out.contains("Error: "));
        assert!(session(":explain [[[").contains("Error: "));
        assert!(session(":load /nonexistent").contains("Error loading file: "));
    }

    #[cfg(not(feature = "url"))]
    #[test]
    fn test_url_says_that_support_is_not_built_in() {
        assert!(session(":url http://127.0.0.1").contains("URL support not available"));
    }

    #[cfg(feature = "url")]
    #[test]
    fn test_url_reports_a_failed_fetch() {
        assert!(session(":url nonsense").contains("Error fetching URL: invalid URL"));
    }

    #[test]
    fn test_selector_lists_at_most_ten_matches() {
        let ten = loaded_session(&"<p>x</p>".repeat(10), "p");
        assert!(ten.contains("[10] <p> x"));
        assert!(!ten.contains("more"));

        let eleven = loaded_session(&"<p>x</p>".repeat(11), "p");
        assert!(!eleven.contains("[11]"));
        assert!(eleven.contains("... and 1 more"));
    }

    #[test]
    fn test_one_line_collapses_and_trims_whitespace() {
        assert_eq!(one_line("  spaced\n   text  "), "spaced text");
        assert_eq!(one_line("a\r\n\tb\u{2028}c"), "a b c");
        assert_eq!(one_line(" \n "), "");
    }

    #[test]
    fn test_selector_output_is_one_line_per_match_truncated_after_collapsing() {
        let html = format!("<p>  a\n{}b  </p>", " ".repeat(100));
        assert!(loaded_session(&html, "p").contains("[1] <p> a b\n"));
    }

    #[test]
    fn test_tree_counts_only_the_elements_past_the_cap() {
        // html, head and body come on top of the paragraphs.
        assert!(!loaded_session(&"<p></p>".repeat(97), ":tree").contains("more elements"));
        assert!(loaded_session(&"<p></p>".repeat(98), ":tree").contains("... 1 more elements"));
    }

    #[test]
    fn test_xml_documents_keep_the_case_of_names() {
        let mut repl = Repl::new().with_markup(Markup::Xml);
        let mut out = Vec::new();

        repl.load("<r><Loc>x</Loc></r>", &mut out).unwrap();
        repl.execute_selector("loc", &mut out).unwrap();

        assert_eq!(String::from_utf8(out).unwrap(), "Loaded 19 bytes of XML\n[1] <Loc> x\n");
    }

    #[test]
    fn test_a_terminal_session_shows_controls_as_text() {
        let mut repl = Repl::new();
        let html = "<p\x1b id=\"a&#27;\" class=\"b&#7;\">c&#27;[2J&#127;\u{9b}</p\x1b>";
        repl.load(html, &mut io::sink()).unwrap();
        let mut out = Vec::new();

        let mut terminal = TerminalWriter::new(&mut out, Controls::Escape, Notation::Text);
        repl.run("p\\1b \n:tree\n:bad\x1b\n:load /no\x1b\n:history".as_bytes(), &mut terminal)
            .unwrap();

        let out = String::from_utf8(out).unwrap();
        assert!(!out.contains(|c: char| c.is_control() && c != '\n'), "{out:?}");
        assert!(out.contains("[1] <p\\x1b> c\\x1b[2J\\x7f\\x9b\n"), "{out}");
        assert!(out.contains("p\\x1b#a\\x1b.b\\x07\n"), "{out}");
        assert!(out.contains("Unknown command: :bad\\x1b."), "{out}");
    }

    #[test]
    fn test_reload_replaces_the_document() {
        let mut repl = Repl::new();
        repl.load("<div>First</div>", &mut io::sink()).unwrap();
        repl.load("<span>Second</span>", &mut io::sink()).unwrap();

        let mut out = Vec::new();
        repl.execute_selector("div", &mut out).unwrap();

        assert_eq!(String::from_utf8(out).unwrap(), "No matches found.\n");
    }

    #[test]
    fn test_load_over_max_depth_keeps_the_previous_document() {
        let mut repl = Repl::new();
        repl.load("<p>kept</p>", &mut io::sink()).unwrap();

        let mut out = Vec::new();
        repl.load(&"<div>".repeat(600), &mut out).unwrap();
        repl.execute_selector("p", &mut out).unwrap();

        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with("Error parsing HTML: maximum nesting depth"), "{out}");
        assert!(out.ends_with("[1] <p> kept\n"), "{out}");
    }

    #[test]
    fn test_repl_load_large_document() {
        let mut repl = Repl::new();
        let large_doc = format!("<html>{}</html>", "<div>content</div>".repeat(10000));
        repl.load(&large_doc, &mut io::sink()).unwrap();
        assert!(repl.soup.is_some());
    }
}
