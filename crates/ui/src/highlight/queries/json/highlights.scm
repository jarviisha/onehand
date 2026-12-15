; Taken as data from gpui-component 0.8.0, src/highlighter/languages/json/highlights.scm
; Apache-2.0, Copyright 2024 - 2026 Longbridge. Upstream notes, where any, follow.

(comment) @comment

(string) @string
(escape_sequence) @string.escape

(number) @number

(pair key: (string) @property)

[
  (true)
  (false)
] @boolean

(null) @constant.builtin

[
  ","
  ":"
  "{"
  "}"
  "["
  "]"
] @punctuation
