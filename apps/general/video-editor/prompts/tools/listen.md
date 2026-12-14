+++
name = "Listen"

[params]
source = "\"program\" for the timeline's mix (the default), or a media file path or id."
from = "Start of the span to measure; the start when omitted."
to = "End of the span to measure; the end when omitted."
silence = "Level in dBFS below which a stretch counts as quiet; -50 when omitted."
shortest = "Shortest quiet stretch to report; 0.4 s when omitted."
beats = "Also find the tempo, beats and onsets."
curve = "Points of short-term loudness to list across the span, up to 400; none when omitted."
+++

Measures sound the EBU R128 way: integrated loudness, loudness range, true and sample peak, loudest moments, quiet stretches, and on request tempo, beats, onsets and the loudness curve. Program times are timeline times; media times count from the file's start. A media file's first measurement decodes all of it; later calls answer at once.
