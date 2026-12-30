# Selectors

## Supported

| Group | Syntax |
|---|---|
| Simple | `*`, `tag`, `.class`, `#id`, lists `a, b` |
| Combinators | `a b`, `a > b`, `a + b`, `a ~ b` |
| Attributes | `[k]`, `[k=v]`, `[k~=v]`, `[k\|=v]`, `[k^=v]`, `[k$=v]`, `[k*=v]`, `[k=v i]` |
| Position | `:first-child`, `:last-child`, `:only-child`, `:nth-child()`, `:nth-of-type()` and the other `of-type` forms, `:empty`, `:root` |
| Logical | `:not()`, `:is()`, `:where()`, `:has()` |
| Forms and links | `:checked`, `:disabled`, `:enabled`, `:required`, `:optional`, `:link`, `:lang()` |
| Text | `:-scrape-contains("text")` |

```console
$ scrape 'li:-scrape-contains("Gadget")' page.html
Gadget
$ scrape -1 'li:has(.price) a' page.html
Widget
$ scrape -a href 'a:not(.nav)[href$="t"]' page.html
/widget
/gadget
```

## Rejected

Exit 2. For `::text`, `::attr()`, `:contains()` and XPath the message carries a hint.

| Written | Write instead |
|---|---|
| `a::text` | `a`: text is the default output |
| `a::attr(href)` | `-a href 'a'`, or `name=a@href` in an `--each` field |
| `:contains("x")` | `:-scrape-contains("x")` |
| `:eq(n)`, `:first` | `:nth-child()`, `-1`, `--limit` |
| `:hover` and other states of a browser | nothing: there is no browser |
| `[k!=v]` | `:not([k=v])` |
| `//div` (XPath) | a CSS selector |

## The document is the one a browser would build

The HTML parser adds `html`, `head`, `body` and `tbody` and closes elements as a browser does, so
a selector written against the source may miss.

```console
$ scrape 'table > tr' t.html; echo "exit=$?"
exit=1
$ scrape 'table > tbody > tr:nth-child(2) td:first-child' t.html
a
```

`--explain` shows what a selector means and how specific it is:

```bash
scrape --explain 'li.product > a'
```

## Fields of --each

A field is matched below the record element. Ancestor parts of its selector may match outside the
record, as `querySelectorAll` does. `:scope`, or nothing before `@ATTR`, is the record itself.
