# Native asset test fixtures

`native-pixel.png` is an original 2x2 RGBA image: red, half-transparent green, blue and transparent white. `native-geometry.ttf` is an original synthetic TrueType font built with FontTools FontBuilder: rectangle outlines for .notdef, A, V and 月, plus space. Both fixtures are created for this project and covered by the engine MIT license; they contain no game, player-font or firmware data. The font is deliberately incomplete to exercise per-character fallback. It is not a substitute for or a redistribution of Jinling/Jinwen.

`native-latin.ttf` is a derivative of the same original synthetic font, with 月 removed from the Unicode cmaps so tests exercise a real cross-face fallback, not only missing files.

`native-overhang.ttf` derives only from the original geometry fixture, changing A advance/bearing to exercise negative left bearing and right ink overhang in UI width/origin comparisons.
