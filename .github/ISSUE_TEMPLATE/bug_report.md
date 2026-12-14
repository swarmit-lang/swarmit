---
name: Bug report
about: Report a compiler crash, wrong diagnostic, miscompilation, or runtime issue
title: ""
labels: ["C-bug"]
---

<!--
Please provide a minimal SwarmIt (.swt) program that reproduces the issue.
Don't report security issues here; see SECURITY.md.
-->

### Code

```swarmit
module repro

<code>
```

### Command

```bash
swarmit <check|test|run|build> repro.swt [flags]
```

### Expected behavior

<!-- What did you expect to happen? -->

### Actual behavior

<!-- What happened instead? Include full output; `--json` output is especially helpful. -->

```text
<output>
```

### Environment

- `swarmit` version / commit:
- `rustc --version`:
- OS:
