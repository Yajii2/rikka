+++
name = "Items"

[params]
name = "The undo step, in the person's language: \"Add the lower third\"."
steps = "In order, each {\"op\", fields}."
+++

Adds and changes what draws on the picture as one undo step. New items start `at` (playhead) for `length` or `until` (3 s) on `layer` (just in front of what shows there), centred unless given a `position`.

Placement fields for any item: `position` [x, y], `anchor` [x, y], `zoom`, `aspect`, `rotation`, `opacity`, `three_d`, then `depth`, `tilt_x`, `tilt_y`.

- `text`: `text` (lines split by "\n"), `font` family (Noto Sans CJK JP), `size` px, `weight` 1–1000 (700), `italic`, `color`, `align` left|center|right, `wrap` width px, `letter_spacing` px, `line_spacing` (1.2), `outlines` [{`color`, `width`}] up to 2 (a black edge), `shadow` {`color`, `offset` [x, y], `blur`}, `band` {`color`, `padding`, `radius`} behind the text.
- `shape`: `shape` {{shapes}}, `width`, `height`, `corner` radius, `sides`, `points`, `fill` colour or "none", `stroke` {`color`, `width`} or "none".
- `line`: `from` [x, y] `to` [x, y], `color`, `width` px, `arrow`.
- `range`: an effect range: `area` whole or a shape, `width`, `height`, `corner`, `feather` px, `invert`, with one `effect` and its `params` (a Gaussian blur).
- `camera`: a 2.5D camera that films every layer below it: `interest` [x, y], `dolly` px, `zoom`, `roll`, `pan`, `tilt`, `angle` of view.
- `set`: changes `clip`, any kind, with the fields its kind takes; footage also takes `radius` for rounded corners, `flip_horizontal` and `flip_vertical`. A value that is keyed changes at the playhead.
- `captions`: `lines` [{`text`, `from`, `to`}] as text items on one `layer` (in front of everything), white with a black edge near the bottom, wrapped to the frame; text fields and placement fields restyle them all.
