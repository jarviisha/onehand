; Taken as data from gpui-component 0.8.0, src/highlighter/languages/html/injections.scm
; Apache-2.0, Copyright 2024 - 2026 Longbridge. Upstream notes, where any, follow.

((script_element
  (raw_text) @injection.content)
 (#set! injection.language "javascript"))

((style_element
  (raw_text) @injection.content)
 (#set! injection.language "css"))