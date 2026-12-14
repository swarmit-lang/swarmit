---
name: Bug report
about: Report a compiler crash, wrong diagnostic, miscompilation, or runtime issue
title: ""
labels: ["C-bug"]
---

<!--
Please provide a minimal SwarmX (.sw) program that reproduces the issue.
Don't report security issues here; see SECURITY.md.
-->

### Code

```swarmx
module repro

<code>
```

### Command

```bash
swarmx <check|test|run|build> repro.sw [flags]
```

### Expected behavior

<!-- What did you expect to happen? -->

### Actual behavior

<!-- What happened instead? Include full output; `--json` output is especially helpful. -->

```text
<output>
```

### Environment

- `swarmx` version / commit:
- `rustc --version`:
- OS:
