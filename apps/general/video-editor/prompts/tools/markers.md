+++
name = "Markers"

[params]
name = "The undo step, in the person's language: \"Mark the chapters\"."
steps = "In order, each {\"op\", fields}."
+++

Places markers and In/Out as one undo step. Markers sit on the timeline, or on `clip` where they follow its source.

- `add`: a marker `at` (playhead) for `length`, with `name`, `note` and `color` {{marker_colors}}.
- `set`: changes `marker` (its number), its time `at` and the other fields.
- `remove`: deletes `marker`.
- `clear`: deletes every marker of the timeline or `clip`.
- `mark_in`, `mark_out`: In and Out `at` a time; Out ends just before it. Export with range `marks` renders In to Out.
- `clear_marks`: forgets In and Out.
