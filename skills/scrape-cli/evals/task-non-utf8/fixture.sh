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
  printf '<!DOCTYPE html><html><head><meta charset="windows-1251"><title>Меню</title>'
  styles
  printf '</head><body>'
  menu
  printf '<ul>'
  for i in $(seq 1 500); do
    printf '<li class="dish"><b>Блюдо %03d</b> <i>Только по будням, хлеб в подарок.</i></li>' "$i"
  done
  printf '</ul><!-- <p id="today">Щи вчерашние</p> --><p id="today">Борщ с пампушками и сметаной</p><ul>'
  for i in $(seq 501 700); do
    printf '<li class="dish"><b>Блюдо %03d</b></li>' "$i"
  done
  printf '</ul></body></html>\n'
} | iconv -f UTF-8 -t CP1251 > menu.html
