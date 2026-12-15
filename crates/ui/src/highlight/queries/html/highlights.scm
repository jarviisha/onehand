; Taken as data from gpui-component 0.8.0, src/highlighter/languages/html/highlights.scm
; Apache-2.0, Copyright 2024 - 2026 Longbridge. Upstream notes, where any, follow.

(tag_name) @tag
(erroneous_end_tag_name) @tag.error
(doctype) @constant
(attribute_name) @attribute
(attribute_value) @string
(comment) @comment

[
  "<"
  ">"
  "</"
  "/>"
] @punctuation.bracket