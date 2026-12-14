+++
name = "Effects"

[params]
name = "The undo step, in the person's language: \"Warm the grade\"."
steps = "In order, each {\"op\", fields}."
+++

Edits the effect stacks of footage, items and effect ranges as one undo step; a stack applies its slots top to bottom, counting from 1. `params` take an effect's settings; omitted ones keep their value (their default for a new slot) and unknown or out-of-range ones are refused.

- `add`: `effect` with `params` at the end of each of `clips`.
- `set`: changes `params` of `clip`'s `slot`; keyed knobs change at the playhead.
- `remove`: deletes `clip`'s `slot`.
- `move`: moves `clip`'s `slot` `to` another slot.
- `enable`: turns `clip`'s `slot` `on` or off.
- `clear`: removes every effect of `clips`.

Effects with their settings as range =default; `{…}` groups nested settings, `a|b` names groups that share them, colours are "#rrggbb", curves are [[input, output], …] in 0–1, levels in 0–255:
{{effects}}
