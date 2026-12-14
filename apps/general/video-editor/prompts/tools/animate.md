+++
name = "Animate"

[params]
name = "The undo step, in the person's language: \"Slide the title in\"."
steps = "In order, each {\"op\", fields}."
+++

Animates clips as one undo step.

- `key`: sets `keys` [{`at`, `value`, `ease`}] on `clip`'s `property`; `value` is a number, [x, y] or a colour (the value there when omitted), `ease` shapes the change leaving the key: {{interpolations}} or an easing.
- `unkey`: removes `clip`'s `property` key `at` a time, or every key.
- `tween`: a simple motion between the clip's first and last frame: `on` keys every placement value at both ends, false flattens it at the playhead; `ease` an easing; `reverse` swaps the ends.
- `preset`: `clip`'s `way` in|out|loop becomes `kind` ({{animations}} for in and out; {{loops}} for loop; none removes it) lasting `length` (15 frames; a loop's period), with `ease`, `strength`, `direction` {{directions}}, and for text `letters` true or a delay in frames between letters.

Properties: `position`, `anchor`, `zoom`, `aspect`, `rotation`, `opacity`, with 3D `depth`, `tilt_x`, `tilt_y`; shapes `width`, `height`, `corner`, `fill`, `stroke`, `stroke_width`; lines `end`, `stroke`, `stroke_width`; text `size`, `color`, `spacing`, `reveal`; sound `volume`, `pan`; cameras `interest`, `dolly`, `zoom`, `roll`, `pan`, `tilt`, `angle`; effect knobs `effect.<slot>.<setting>` such as `effect.1.radius`.

Easings: {{easings}}.
