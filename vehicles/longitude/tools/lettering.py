"""Engraved lettering, drawn with strokes of its own on a grid four wide and six high."""
import math

# Strokes of each letter as grid points, x and y in one number: 26 is x 2, y 6. Y counts up.
STROKES = {
    "A": "00 04 26 44 40|02 42", "B": "00 06 36 45 44 33 03|33 42 41 30 00", "C": "45 36 16 05 01 10 30 41",
    "D": "00 06 26 44 42 20 00", "E": "46 06 00 40|03 33", "F": "46 06 00|03 33", "G": "45 36 16 05 01 10 30 41 43 23",
    "H": "00 06|40 46|03 43", "I": "20 26", "L": "06 00 40", "M": "00 06 23 46 40", "N": "00 06 40 46",
    "O": "10 01 05 16 36 45 41 30 10", "P": "00 06 36 45 44 33 03", "R": "00 06 36 45 44 33 03|23 40",
    "S": "45 36 16 05 04 13 33 42 41 30 10 01", "T": "06 46|26 20", "U": "06 01 10 30 41 46", "V": "06 20 46",
    "X": "00 46|06 40", "Y": "06 23 46|23 20", "K": "00 06|46 03 40", "/": "00 46", "-": "03 43", " ": "",
    # The arrow through a D of the direct-to key, and the ends of an arrow.
    ">": "00 06 26 44 42 20 00|23 83|64 83 62", "^": "04 26 44|26 20", "~": "02 20 42|20 26",
}


def width(text, high):
    """The width of a line of `text` whose letters are `high`."""
    return (5.6 * len(text) - 1.6) * high / 6


def strokes(text, high):
    """Quads of `text` around the origin, each four points right and up of it in metres."""
    cell, half = high / 6, high * 0.065
    left = -width(text, high) / 2
    for place, letter in enumerate(text):
        for line in filter(None, STROKES[letter].split("|")):
            points = [(left + (int(p[0]) + 5.6 * place) * cell, (int(p[1]) - 3) * cell) for p in line.split()]
            for (x0, y0), (x1, y1) in zip(points, points[1:]):
                length = math.hypot(x1 - x0, y1 - y0)
                dx, dy = (x1 - x0) / length * half, (y1 - y0) / length * half
                yield [(x0 - dx - dy, y0 - dy + dx), (x0 - dx + dy, y0 - dy - dx), (x1 + dx + dy, y1 + dy - dx), (x1 + dx - dy, y1 + dy + dx)]
