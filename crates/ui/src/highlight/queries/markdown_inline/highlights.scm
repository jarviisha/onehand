; Taken as data from gpui-component 0.8.0, src/highlighter/languages/markdown_inline/highlights.scm
; Apache-2.0, Copyright 2024 - 2026 Longbridge. Upstream notes, where any, follow.

[
  (code_span)
] @text.code.span

[
  (emphasis_delimiter)
  (code_span_delimiter)
] @punctuation.delimiter

((emphasis) @emphasis
  (#set! highlight.allow-overlap))

((strong_emphasis) @emphasis.strong
  (#set! highlight.allow-overlap))

[
  (link_destination)
  (uri_autolink)
] @link_uri

[
  (link_label)
  (link_text)
  (image_description)
] @link_text
