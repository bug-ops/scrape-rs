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
  printf '<!DOCTYPE html><html><head><title>Report</title>'
  styles
  printf '</head><body>'
  menu
  printf '<table id="shipping"><tbody>'
  for i in $(seq 1 700); do
    printf '<tr><td>Route %d</td><td>%d days</td><td>depot %d</td></tr>' "$i" $((i % 9 + 1)) $((i % 13))
  done
  printf '</tbody></table><table id="stock"><thead><tr><th>Name</th><th>Qty</th><th>Price</th></tr></thead><tbody>'
  printf '<template><tr><td class="name">Part 00</td><td>0</td><td><b>0.00</b></td></tr></template>'
  for i in $(seq 1 30); do
    name=$(printf 'Part %02d' "$i")
    if [ "$i" -eq 17 ]; then name='Bolt, hex'; fi
    qty=$((i * 7 % 50))
    badge=''
    if [ $((i % 5)) -eq 0 ]; then badge='<span class="badge">New</span>'; fi
    old=''
    if [ $((i % 4)) -eq 0 ]; then old="<s>$((i / 2)).40</s> "; fi
    price="<b>$i.99</b>"
    if [ "$i" -eq 12 ]; then price=''; fi
    if [ $((i % 6)) -eq 0 ]; then
      printf '<!-- <tr><td class="name">%s</td><td>%d</td><td><b>%d.10</b></td></tr> -->' "$name" $((qty + 100)) "$i"
    fi
    printf '<tr><td class="name"><script>seen(%d)</script><span>%s</span>%s</td><td>%d</td><td>%s%s</td></tr>' \
      "$i" "$name" "$badge" "$qty" "$old" "$price"
  done
  printf '</tbody></table></body></html>'
} > report.html
