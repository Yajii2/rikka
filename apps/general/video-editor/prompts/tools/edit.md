+++
name = "Edit"

[params]
name = "The undo step, in the person's language: \"Tighten the interview\"."
steps = "In order, each {\"op\", fields}; later steps see what earlier ones did."
+++

Changes the timeline as one undo step and answers what each step did. `clips` lists clip ids; linked partners join in unless `alone` is true.

- `lay`: places `excerpts` [{`media` path or id, `from`, `to` source times (the whole file), `streams` both|picture|sound (both)}] end to end from `at` (end) on `layer` (0), `placing` overwrite (replaces what lies there) or insert (pushes every unlocked layer later).
- `move`: shifts `clips` `by` a length or `to` a time (the first clip's start), and `layers` up (positive) or down; it overwrites what it lands on.
- `trim`: moves the `edge` head|tail of `clips` `by` or `to`; positive `by` moves the edge later. `ripple` also shifts everything after the edit point on every unlocked layer.
- `roll`: moves the cut at the `edge` of `clips` `by` or `to`, trimming both neighbours.
- `slip`: shows other source frames in `clips` `by` frames, keeping their place.
- `slide`: moves `clips` `by` frames between their neighbours, which trim to fit.
- `split`: cuts `clips` (every unlocked clip there) `at` (playhead).
- `delete`: removes `clips`; `ripple` closes the gap where every layer is clear.
- `extract`: removes `spans` [{`from`, `to`}] across every unlocked layer and closes them.
- `speed`: `percent` 10–400 for footage `clips`; the clip shortens or lengthens to cover the same source.
- `detach`: separates each footage clip's sound onto a linked sound clip on a free layer below.
- `link`, `unlink`: `clips` move together or apart.
- `layer`: `layer` `shown` and `locked`.
