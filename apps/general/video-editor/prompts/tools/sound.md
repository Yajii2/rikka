+++
name = "Sound"

[params]
name = "The undo step, in the person's language: \"Even out the voices\"."
steps = "In order, each {\"op\", fields}."
+++

Sets sound levels as one undo step; linked sound clips join their picture unless `alone`.

- `level`: `volume` 0–200, `pan` -100 (left) to 100, `mute`, `fade_in` and `fade_out` lengths with their `shape` linear|equal_power|s_curve|exponential.
- `normalize`: sets each of `clips` so its sound measures `lufs` (-14), up to a volume of 200; it measures each clip's source first.
- `duck`: keys the volume of `clips` (music) `by` dB (-12) wherever `under` clips or the sound on `under_layers` plays, ramping over `ramp` (0.3 s).

A keyed volume or pan is changed with Animate instead.
