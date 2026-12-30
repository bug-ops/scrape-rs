#!/usr/bin/env bash
set -euo pipefail

styles() {
  printf '<style>'
  for i in $(seq 1 1400); do
    printf '.u-%d{margin:%dpx;padding:%dpx;color:#%06x}' "$i" $((i % 7)) $((i % 11)) $((i * 4099))
  done
  printf '</style><script>window.__state={'
  for i in $(seq 1 2000); do printf '"k%d":"v%d-cache-token",' "$i" $((i * 31)); done
  printf '"end":true};</script>'
}

menu() {
  printf '<nav><ul>'
  for i in $(seq 1 300); do
    printf '<li class="nav-item"><a class="nav-link" href="/category/%d">Category %d</a></li>' "$i" "$i"
  done
  printf '</ul></nav>'
}

{
  printf '<!DOCTYPE html><html><head><base href="https://cdn.shop.example/catalog/v3/"><title>Catalogue</title>'
  styles
  printf '</head><body><a class="featured" href="featured">Featured</a>'
  menu
  for i in 7 19 88; do
    printf '<!-- last season: <li class="card featured"><h3><a href="../items/widget-%d">Widget %d</a></h3></li> -->' "$i" "$i"
  done
  printf '<template id="card"><li class="card featured"><h3><a href="../items/widget-0">Name</a></h3></li></template>'
  printf '<ul class="products">'
  for i in $(seq 1 600); do
    case "$i" in
      37) kind='card featured' ;;
      212) kind='featured card sale' ;;
      389) kind='card new featured' ;;
      544) kind='featured card' ;;
      100 | 300 | 500) kind='card featured-soon' ;;
      *) kind='card' ;;
    esac
    printf '<li data-sku="%d" class="%s"><div class="body"><h3><a href="../items/widget-%d">Widget %d</a></h3><p>Sturdy widget for everyday use, batch %d.</p><ul class="related"><li class="mini"><a href="../items/widget-%d">Goes with it</a></li></ul></div></li>' \
      "$i" "$kind" "$i" "$i" $((i * 17)) $((i + 1000))
  done
  printf '</ul><script>window.cardTemplate = %s;</script></body></html>' \
    "'<li class=\"card featured\"><h3><a href=\"../items/widget-999\">x</a></h3></li>'"
} > page.html
