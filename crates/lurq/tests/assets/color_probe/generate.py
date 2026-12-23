"""Makes LurqColorProbe-Regular.ttf, the font of the tests of `color_graphs`: letters that are graphs of
shapes, and `E`, which is an outline. The font is original test data, released with lurq under the MIT license.

Usage: python generate.py   (requires fontTools)
"""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables import otTables as ot
from fontTools.ttLib.tables.TupleVariation import TupleVariation

def square(left, bottom, right, top):
    pen = TTGlyphPen(None)
    pen.moveTo((left, bottom)); pen.lineTo((left, top)); pen.lineTo((right, top)); pen.lineTo((right, bottom)); pen.closePath()
    return pen.glyph()

empty = TTGlyphPen(None).glyph()
letters = "ABCDEFGHIJK"
shapes = ["whole", "corner", "part", "bar"]
names = [".notdef", *letters, *shapes]
glyphs = {name: empty for name in names} | {
    "E": square(0, 0, 1000, 1000),
    # An outline of its own beside its graph.
    "H": square(0, 0, 1000, 1000),
    "whole": square(0, 0, 1000, 1000), "corner": square(500, 500, 1000, 1000),
    # Its left edge is inside a pixel at 40 pixels an em.
    "part": square(510, 0, 1000, 1000),
    "bar": square(0, 0, 250, 1000),
}
RED, GREEN, BLUE = range(3)
TEXT = 0xFFFF
F = ot.PaintFormat
solid = lambda color: {"Format": F.PaintSolid, "PaletteIndex": color, "Alpha": 1.0}
shape = lambda glyph, paint: {"Format": F.PaintGlyph, "Glyph": glyph, "Paint": paint}
line = {"Extend": "pad", "ColorStop": [{"StopOffset": 0.0, "PaletteIndex": RED, "Alpha": 1.0}, {"StopOffset": 1.0, "PaletteIndex": BLUE, "Alpha": 1.0}]}
graphs = {
    "A": {"Format": F.PaintColrLayers, "Layers": [shape("whole", solid(RED)), shape("corner", solid(BLUE))]},
    "B": shape("whole", {"Format": F.PaintLinearGradient, "ColorLine": line, "x0": 0, "y0": 0, "x1": 1000, "y1": 0, "x2": 0, "y2": 1000}),
    "C": shape("whole", {"Format": F.PaintRadialGradient, "ColorLine": line, "x0": 500, "y0": 500, "r0": 0, "x1": 500, "y1": 500, "r1": 500}),
    "D": {"Format": F.PaintComposite, "CompositeMode": "src_in", "SourcePaint": shape("whole", solid(GREEN)), "BackdropPaint": shape("corner", solid(RED))},
    "F": shape("whole", solid(TEXT)),
    "G": shape("whole", {"Format": F.PaintSweepGradient, "ColorLine": line, "centerX": 500, "centerY": 500, "startAngle": 0, "endAngle": 360}),
    "H": shape("corner", solid(BLUE)),
    "I": shape("part", {"Format": F.PaintComposite, "CompositeMode": "src_over", "SourcePaint": solid(RED), "BackdropPaint": solid(RED)}),
    # Rings 200 wide, the first from 100 to 300 off the middle.
    "J": shape("whole", {"Format": F.PaintRadialGradient, "ColorLine": line | {"Extend": "repeat"}, "x0": 500, "y0": 500, "r0": 100, "x1": 500, "y1": 500, "r1": 300}),
    "K": shape("bar", solid(RED)),
}
font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder(names)
font.setupCharacterMap({ord(name): name for name in letters})
font.setupGlyf(glyphs)
# The side bearing is the outline's left edge: a rasterizer moves the outline by the difference.
font.setupHorizontalMetrics({name: (1000, {"corner": 500, "part": 510}.get(name, 0)) for name in names})
font.setupHorizontalHeader(ascent=1000, descent=0)
# fontdb takes no font without a PostScript name.
font.setupNameTable({"familyName": "Lurq Color Probe", "styleName": "Regular", "psName": "LurqColorProbe-Regular"})
font.setupOS2(sTypoAscender=1000, usWinAscent=1000, usWinDescent=0)
font.setupPost()
# At the weight 900 the bar is three quarters wide.
font.setupFvar([("wght", 400, 400, 900, "Weight")], [])
wider = TupleVariation({"wght": (0.0, 1.0, 1.0)}, [(0, 0), (0, 0), (500, 0), (500, 0), (0, 0), (0, 0), (0, 0), (0, 0)])
font.setupGvar({name: [wider] if name == "bar" else [] for name in names})
font.setupCOLR(graphs, version=1, clipBoxes={name: (0, 0, 1000, 1000) for name in graphs})
font.setupCPAL([[(1.0, 0, 0, 1.0), (0, 1.0, 0, 1.0), (0, 0, 1.0, 1.0)]])
font.save(Path(__file__).parent / "LurqColorProbe-Regular.ttf")
