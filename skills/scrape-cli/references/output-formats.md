# Output formats

## Contents

- [Text](#text)
- [JSON](#json)
- [Records](#records)
- [CSV](#csv)
- [Several files](#several-files)
- [Recipes](#recipes)
- [Other options](#other-options)

## Text

One match per line (`-o text`, the long form is `--output`). `-a ATTR` (`--attribute`) prints one
attribute. With `-s NAME=SELECTOR` (`--select`) lines read `name: value`, and every positional
argument is a file. `-0` (`--null`) ends each value with NUL; use it when values can hold line
breaks.

## JSON

One selector gives an array of `{"attrs","html","text"}`; `-s` gives an object of name to array.
`--json-keys` keeps only the keys you list. `-p` (`--pretty`) indents. Nothing matched prints `[]`
and exits 1.

```console
$ scrape -o json --json-keys text -s name='li.product a' -s price='.price' page.html
{"name":[{"text":"Widget"},{"text":"Gadget"},{"text":"Doohickey"}],"price":[{"text":"$19.99"},{"text":"$5.00"}]}
```

The two arrays are not paired by record: one product has no price.

## Records

`--each SELECTOR` prints one record per match, with the `-s` fields read inside it: JSON one
object per line, CSV one row. `NAME=SELECTOR` is the text of the first match below the record,
`NAME=SELECTOR@ATTR` an attribute of it. A missing value is `null` or an empty cell. `--limit N`
and `-1` (`--first`) count records.

```console
$ scrape --each 'li.product' --limit 2 -o json -s name=a -s url=a@href page.html
{"name":"Widget","url":"/widget"}
{"name":"Gadget","url":"/gadget"}
```

## CSV

`-o csv` needs `-s`. Without `--each`, row n holds the n-th match of each selector, so a value
missing from one record moves later values up. `--each` keeps records together. For a spreadsheet
add `--escape-formulas`, which puts `'` before a cell that starts like a formula.

```console
$ scrape --each li -o csv --escape-formulas -s value=b sheet.html
value
'=1+1
```

## Several files

Output names the file when there are several (`-H`, `--with-filename`, forces it and
`--no-filename` drops it). JSON is one `{"file":..,"results":..}` document per line, or
`{"file":..,"record":..}` with `--each`. CSV is one table with `file` first. `-j N`
(`--parallel`, at most 1024) sets the threads; `-q` (`--quiet`) drops error messages.

```console
$ scrape --each li.product -1 -o json -s name=a page.html page.html
{"file":"page.html","record":{"name":"Widget"}}
{"file":"page.html","record":{"name":"Widget"}}
```

## Recipes

Tables: match the rows with `--each`, then pick cells by position.

```console
$ scrape --each 'tbody tr:has(td)' -o csv -s name='td:nth-child(1)' -s qty='td:nth-child(2)' t.html
name,qty
a,1
```

JSON-LD, meta tags, XML:

```console
$ scrape 'script[type="application/ld+json"]' ld.html
{"name":"Widget","price":"19.99"}
$ scrape -a content 'meta[property="og:title"]' meta.html
T
$ scrape -a href 'base' meta.html
https://example.com/dir/
$ scrape --xml 'item > title' feed.xml
One
```

Input that is not UTF-8 needs `--encoding`: `auto`, or a label such as `windows-1251`.

```console
$ printf '<p>caf\351</p>' | scrape --encoding auto 'p'
café
```

## Other options

- `--separator S` goes between the pieces of text of a match, `--strip` trims them.
- `--exclude SELECTOR` leaves matching descendants out of the text.
- `--stream` prints an attribute while reading, without building a document. It needs `-a`, plain
  text and a selector without combinators.
- `-c never` (`--color`) turns color off; pipes get none by default.
