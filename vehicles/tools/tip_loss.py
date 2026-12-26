"""Thrust lost to compressibility at the propeller tips, by the method in the appendix of NACA TR 639.

The propeller tables of vehicles/tools/propeller_bem.py hold for low tip speed. TR 639 corrects them
with measured factors on the thrust and power coefficients, by tip Mach number and by the share of the
stalled thrust coefficient the blades carry: a loaded climb loses far more than level flight. JSBSim's
own CT_MACH table knows only the Mach number, so the loss goes in as a force against the thrust.
"""
import math

RATIOS = [n / 10 for n in range(25)]  # advance ratios of the loss table
POWERS = [0.02 + n / 100 for n in range(29)] + [0.35, 0.4, 0.45, 0.55]  # and its power coefficients


def grid(text):
    """Columns, rows and values of a two-way JSBSim table body."""
    lines = [[float(x) for x in line.split()] for line in text.splitlines()]
    return lines[0], [r[0] for r in lines[1:]], [r[1:] for r in lines[1:]]


def span(keys, x):
    """The cell of a rising list that holds `x`, and the place in it, held at the ends."""
    i = min(max(sum(k <= x for k in keys) - 1, 0), len(keys) - 2)
    return i, min(max((x - keys[i]) / (keys[i + 1] - keys[i]), 0.0), 1.0)


def read(table, row, column):
    """A two-way table, linear between its points."""
    columns, rows, values = table
    (i, u), (k, w) = span(rows, row), span(columns, column)
    near, far = (values[n][k] * (1 - w) + values[n][k + 1] * w for n in (i, i + 1))
    return near * (1 - u) + far * u


class TipLoss:
    """Net thrust over the thrust of the low-speed tables, at the same shaft power."""

    def __init__(self, spec, ct, cp):
        loss = spec["tip_loss"]
        self.stall, self.machs = loss["thrust_coefficient_at_stall"], loss["tip_mach"]
        self.ct, self.cp = grid(ct), grid(cp)
        self.thrust, self.power = ((self.machs, loss["share_of_stalled_thrust"], loss[k]) for k in ("thrust_factor", "power_factor"))

    def coefficient(self, j, power, mach):
        """Thrust coefficient at the blade angle that absorbs `power`; `mach` None leaves the loss out.

        The stops do not limit the angle: at a stop both angles would be equal and hide the loss.
        """
        def factor(table, angle):
            return 1.0 if mach is None else read(table, read(self.ct, j, angle) / self.stall, mach)
        low, high = self.ct[0][0], self.ct[0][-1]
        for _ in range(40):
            angle = (low + high) / 2
            if read(self.cp, j, angle) * factor(self.power, angle) < power:
                low = angle
            else:
                high = angle
        return read(self.ct, j, angle) * factor(self.thrust, angle)

    def table(self, pad):
        """Three-way JSBSim table: advance ratio down, power coefficient across, one block for each tip Mach number.

        The steps are fine because the loss changes quickly near the stall. It is never a gain.
        """
        out = ""
        for mach in self.machs:
            out += f'{pad}<tableData breakPoint="{mach:g}">\n{pad}      ' + "".join(f"{c:>9g}" for c in POWERS) + "\n"
            for j in RATIOS:
                line = ""
                for power in POWERS:
                    plain = self.coefficient(j, power, None)
                    ratio = self.coefficient(j, power, mach) / plain if plain > 0.005 else 1.0
                    line += f"{min(max(ratio, 0.4), 1.0):>9.4f}"
                out += f"{pad}{j:>6.1f}{line}\n"
            out += f"{pad}</tableData>\n"
        return out


def tip_mach_factor(diameter_ft, gear_ratio):
    """Rotational tip Mach number for each engine rev/min and ft/s of the speed of sound."""
    return math.pi * diameter_ft * gear_ratio / 60
