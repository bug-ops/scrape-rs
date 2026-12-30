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
  printf '<!DOCTYPE html><html><head><title>Shop</title>'
  styles
  printf '</head><body>'
  menu
  printf '<ul class="products">'
  for i in $(seq 1 400); do
    name=$(printf 'Product %03d' "$i")
    printf '<li class="product"><a class="title" href="/p/%d">%s</a><p>In stock, ships in %d days.</p><div class="buy">' "$i" "$name" $((i % 5 + 1))
    if [ $((i % 3)) -eq 1 ] || [ "$i" -eq 58 ] || [ "$i" -eq 203 ] || [ "$i" -eq 341 ]; then
      printf '<s class="price was">$%d.50</s>' $((i % 70 + 20))
    fi
    case "$i" in
      58 | 203 | 341) ;;
      *) printf '<span class="price now">$%d.99</span>' $((i * 13 % 90 + 10)) ;;
    esac
    printf '</div><aside class="related"><span class="title">Accessory %d</span> <span class="price now">$%d.99</span></aside></li>' "$i" $((i % 8 + 1))
  done
  printf '</ul></body></html>'
} > shop.html
