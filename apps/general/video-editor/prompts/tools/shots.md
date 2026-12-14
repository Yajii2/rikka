+++
name = "Shots"

[params]
media = "An absolute file path or a media id such as \"m3\"."
sheet = "A picture of every shot's middle frame, labelled with its number and time; true when omitted."
width = "Pixels per still, 32–{{largest_tile}}; small when omitted."
+++

Finds the cuts inside a video file and answers its shots with their source times, plus a contact sheet. The first look at a long file decodes all of it, which takes a while; later calls answer at once.
