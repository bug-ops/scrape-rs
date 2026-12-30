---
tags: [task]
max_turns: 15
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill, Bash]
---

Convert the stock table (id "stock") in report.html to CSV with the header name,qty,price. Use the product name alone, without badges, and the current price; struck-through prices are old ones, and a row without a current price has an empty cell. Print the whole CSV in your answer, one row per line, with no padding.
