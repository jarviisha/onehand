; Taken as data from gpui-component 0.8.0, src/highlighter/languages/rust/injections.scm
; Apache-2.0, Copyright 2024 - 2026 Longbridge. Upstream notes, where any, follow.

((macro_invocation
  (token_tree) @injection.content)
 (#set! injection.language "rust")
 (#set! injection.include-children))

((macro_rule
  (token_tree) @injection.content)
 (#set! injection.language "rust")
 (#set! injection.include-children))