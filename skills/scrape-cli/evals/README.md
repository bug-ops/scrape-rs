# Evals

Every run is a paid model call, so they run before a release, not on every pull request. Bound the
cost with `--max-cost-usd`. The `scrape` on `PATH` must be the version the skill requires.

Triggering (`tune` cases to adjust the description, `held-out` to judge it):

```bash
claude plugin eval skills/scrape-cli --case 'trigger-*' --runs 3 --threshold 0.5 --ablation none
```

Tasks, with and without the skill (the fixtures are written by `fixture.sh`):

```bash
claude plugin eval skills/scrape-cli --case 'task-*' --runs 3 --ablation with-without \
  --scaffold --allow-tools 'Bash(scrape:*)' Write
```
