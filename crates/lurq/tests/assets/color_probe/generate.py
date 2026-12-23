"""Makes LurqColorProbe-Regular.ttf, the font of the tests of `color_graphs`: five letters, four of them graphs of
shapes. The font is original test data, released with lurq under the MIT license.

Usage: python generate.py   (requires fontTools)
"""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables import otTables as ot

def square(left, bottom, right, top):
    pen = TTGlyphPen(None)
    pen.moveTo((left, bottom)); pen.lineTo((left, top)); pen.lineTo((right, top)); pen.lineTo((right, bottom)); pen.closePath()
    return pen.glyph()

empty = TTGlyphPen(None).glyph()
names = [".notdef", "A", "B", "C", "D", "E", "whole", "corner"]
glyphs = {".notdef": empty, "A": empty, "B": empty, "C": empty, "D": empty, "E": square(0, 0, 1000, 1000),
          "whole": square(0, 0, 1000, 1000), "corner": square(500, 500, 1000, 1000)}
RED, GREEN, BLUE = range(3)
F = ot.PaintFormat
solid = lambda color: {"Format": F.PaintSolid, "PaletteIndex": color, "Alpha": 1.0}
shape = lambda glyph, paint: {"Format": F.PaintGlyph, "Glyph": glyph, "Paint": paint}
line = {"Extend": "pad", "ColorStop": [{"StopOffset": 0.0, "PaletteIndex": RED, "Alpha": 1.0}, {"StopOffset": 1.0, "PaletteIndex": BLUE, "Alpha": 1.0}]}
graphs = {
    "A": {"Format": F.PaintColrLayers, "Layers": [shape("whole", solid(RED)), shape("corner", solid(BLUE))]},
    "B": shape("whole", {"Format": F.PaintLinearGradient, "ColorLine": line, "x0": 0, "y0": 0, "x1": 1000, "y1": 0, "x2": 0, "y2": 1000}),
    "C": shape("whole", {"Format": F.PaintRadialGradient, "ColorLine": line, "x0": 500, "y0": 500, "r0": 0, "x1": 500, "y1": 500, "r1": 500}),
    "D": {"Format": F.PaintComposite, "CompositeMode": "src_in", "SourcePaint": shape("whole", solid(GREEN)), "BackdropPaint": shape("corner", solid(RED))},
}
font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder(names)
font.setupCharacterMap({ord(name): name for name in "ABCDE"})
font.setupGlyf(glyphs)
# The side bearing is the outline's left edge: a rasterizer moves the outline by the difference.
font.setupHorizontalMetrics({name: (1000, 500 if name == "corner" else 0) for name in names})
font.setupHorizontalHeader(ascent=1000, descent=0)
# fontdb takes no font without a PostScript name.
font.setupNameTable({"familyName": "Lurq Color Probe", "styleName": "Regular", "psName": "LurqColorProbe-Regular"})
font.setupOS2(sTypoAscender=1000, usWinAscent=1000, usWinDescent=0)
font.setupPost()
font.setupCOLR(graphs, version=1, clipBoxes={name: (0, 0, 1000, 1000) for name in graphs})
font.setupCPAL([[(1.0, 0, 0, 1.0), (0, 1.0, 0, 1.0), (0, 0, 1.0, 1.0)]])
font.save(Path(__file__).parent / "LurqColorProbe-Regular.ttf")
