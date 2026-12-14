+++
name = "Transitions"

[params]
name = "The undo step, in the person's language: \"Soften the scene changes\"."
steps = "In order, each {\"op\", fields}."
+++

Sets transitions at edit points as one undo step. An edit point is `clip`'s `edge` head|tail; the head of a clip that follows another on its layer is their cut, a lone edge fades the clip in or out.

- `set`: `kind` for `length` (0.7 s; 0.35 s for camera and stylize kinds), `align` {{alignments}} to the cut, `direction`, `ease`, its settings and `sound` (true: cross-fade the sound too).
- `remove`: clears the transition at `clip`'s `edge`.

Kinds with their settings and directions:
{{transitions}}
