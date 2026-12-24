#!/usr/bin/env python3
"""Grows a cumulus cloud in a small fluid simulation and packs it for the renderer.

The result is `adapters/sim-maplibre/assets/cumulus.bin`: one cloud at five ages, from a
young heap to a tower. `src/atmosphere/cumulus.rs` reads it.

Usage:
  grow_cumulus.py simulate SNAPSHOT_DIR            writes the liquid water every two minutes
  grow_cumulus.py pack SNAPSHOT_DIR cumulus.bin    turns five snapshots into the asset

`simulate` needs numpy and mlx, and takes about 40 minutes on an Apple GPU. `pack` needs
numpy and scipy. Floating point differs between GPUs, so another machine grows a similar
cloud and not the same one.
"""

import struct
import sys
import time
import zlib
from pathlib import Path

import numpy as np

CELLS = 256
BOX_M = 5120.0
END_S = 2160.0
SEED = 11
CLUSTER_M = 950.0  # radius of the group of thermals

GRAVITY = 9.81
CP = 1004.0  # heat capacity of dry air
LATENT = 2.5e6
R_DRY = 287.0
R_VAPOUR = 461.5
THETA_0 = 300.0

AGES_S = (960, 1080, 1200, 1320, 1440)
SQUAT = (1.0, 0.95, 0.86, 0.76, 0.70)  # height kept of each age, as wider clouds look better
STEP_M = 20.0
BASE_M, TOP_M = 1000.0, 4680.0
WIDTH = 208  # cells kept around the cloud
BAND_M = 160.0  # distance to the surface at which the stored shape ends


def saturation_pa(t):
    return 611.2 * np.exp(17.67 * (t - 273.15) / (t - 29.65))


def environment(cells, step):
    """Profiles of a fair day: mixed layer, unstable cloud layer, inversion."""
    z = (np.arange(cells) + 0.5) * step
    theta = THETA_0 + np.clip(z - 850, 0, None) * 3.5e-3 + np.clip(z - 3700, 0, None) * 9e-3
    exner = 1 - np.cumsum(GRAVITY / (CP * theta)) * step
    pressure = 101000.0 * exner ** (CP / R_DRY)
    e = saturation_pa(theta * exner)
    humidity = np.interp(z, [0, 850, 1100, 3500, 3900, 6000], [0.90, 0.90, 0.82, 0.72, 0.45, 0.25])
    vapour = np.minimum(0.0132, humidity * 0.622 * e / (pressure - e))
    return z, theta, exner, pressure, np.where(z < 850, 0.0132, vapour)


class Box:
    """Moist Boussinesq convection in a triply periodic box.

    Sponges at the ground and under the lid return the air to the environment. The state is
    three velocities, liquid water potential temperature and total water. The two scalars are
    departures from the environment.
    """

    def __init__(self, cells, box_m, end_s, seed, cluster_m):
        import mlx.core as mx

        self.mx, self.cells, self.step_m = mx, cells, box_m / cells
        z, theta, exner, pressure, vapour = environment(cells, self.step_m)
        self.z = z
        self.exner, self.pressure = self.column(exner), self.column(pressure)
        self.theta, self.vapour = self.column(theta), self.column(vapour)
        self.theta_slope = self.column(np.gradient(theta, self.step_m))
        self.vapour_slope = self.column(np.gradient(vapour, self.step_m))
        self.buoyant = self.theta * (1 + 0.61 * self.vapour)
        lid = np.clip((z - (box_m - 700)) / 500, 0, 1)
        self.sponge = self.column(np.maximum(lid, np.clip((40 - z) / 40, 0, 1)) / 8.0)
        wave = 2 * np.pi * np.fft.fftfreq(cells, self.step_m)
        rise = 2 * np.pi * np.fft.rfftfreq(cells, self.step_m)
        wave[cells // 2] = 0
        rise[-1] = 0
        self.kx = mx.array(wave.astype("f4")).reshape(cells, 1, 1)
        self.ky = mx.array(wave.astype("f4")).reshape(1, cells, 1)
        self.kz = mx.array(rise.astype("f4")).reshape(1, 1, -1)
        self.k2 = self.kx**2 + self.ky**2 + self.kz**2
        self.inverse_k2 = mx.where(self.k2 > 0, 1 / mx.maximum(self.k2, 1e-20), 0.0)
        self.advance = mx.compile(self.runge_kutta)
        self.start(seed)
        self.thermals(np.random.default_rng(seed), box_m, end_s, cluster_m)

    def column(self, values):
        return self.mx.array(np.asarray(values).astype("f4")).reshape(1, 1, self.cells)

    def forward(self, a):
        return self.mx.fft.rfftn(a, axes=(0, 1, 2))

    def inverse(self, a):
        return self.mx.fft.irfftn(a, s=(self.cells,) * 3, axes=(0, 1, 2))

    def project(self, u, v, w):
        """Removes the divergence, which is what pressure does."""
        a, b, c = self.forward(u), self.forward(v), self.forward(w)
        d = (self.kx * a + self.ky * b + self.kz * c) * self.inverse_k2
        return (
            self.inverse(a - self.kx * d),
            self.inverse(b - self.ky * d),
            self.inverse(c - self.kz * d),
        )

    def transport(self, q, speed, axis):
        """Sixth-order advection with a fourth-difference filter in place of viscosity."""
        near = lambda n: self.mx.roll(q, n, axis)
        m3, m2, m1, p1, p2, p3 = near(3), near(2), near(1), near(-1), near(-2), near(-3)
        slope = (45 * (p1 - m1) - 9 * (p2 - m2) + (p3 - m3)) / 60
        rough = -(p2 + m2 - 4 * (p1 + m1) + 6 * q) / 12
        return (speed * slope - (self.mx.abs(speed) + 0.3) * rough) / self.step_m

    def liquid(self, heat, water):
        mx = self.mx
        t = (self.theta + heat) * self.exner
        e = 611.2 * mx.exp(17.67 * (t - 273.15) / (t - 29.65))
        q = 0.622 * e / (self.pressure - e)
        excess = self.vapour + water - q
        return mx.maximum(0.0, excess / (1 + LATENT * LATENT * q / (CP * R_VAPOUR * t * t)))

    def buoyancy(self, heat, water):
        drops = self.liquid(heat, water)
        theta = self.theta + heat + LATENT / (CP * self.exner) * drops
        air = theta * (1 + 0.61 * (self.vapour + water - drops) - drops)
        return GRAVITY * (air - self.buoyant) / THETA_0

    def tendency(self, state, heating, moistening):
        u, v, w, heat, water = state
        out = [
            -(self.transport(f, u, 0) + self.transport(f, v, 1) + self.transport(f, w, 2))
            - self.sponge * f
            for f in state
        ]
        lift = self.buoyancy(heat, water)
        out[2] = out[2] + (lift - self.mx.mean(lift, axis=(0, 1), keepdims=True))
        out[3] = out[3] - w * self.theta_slope + heating
        out[4] = out[4] - w * self.vapour_slope + moistening
        return out

    def runge_kutta(self, u, v, w, heat, water, heating, moistening, dt):
        first = [u, v, w, heat, water]
        state = first
        for a, b in ((0.0, 1.0), (0.75, 0.25), (1 / 3, 2 / 3)):
            slope = self.tendency(state, heating, moistening)
            state = [a * x + b * (y + dt * q) for x, y, q in zip(first, state, slope)]
            state = [*self.project(*state[:3]), *state[3:]]
        return state

    def start(self, seed):
        """Weak turbulence, strongest in the mixed layer."""
        mx, n, z = self.mx, self.cells, self.z
        mx.random.seed(seed)
        waves = self.forward(mx.random.normal((n, n, n)))
        size = mx.sqrt(self.k2)
        noise = self.inverse(waves * mx.exp(-((size * 60) ** 2)) * (size > 0))
        self.noise = noise = noise / mx.sqrt(mx.mean(noise * noise))
        low = self.column((z < 800) * np.sin(np.pi * np.clip(z / 800, 0, 1)))
        high = self.column((z >= 800) * 0.35)
        wind = self.project(
            0.6 * noise * (low + high),
            0.6 * mx.roll(noise, n // 3, 0) * (low + high),
            0.6 * mx.roll(noise, n // 2, 1) * (low + high),
        )
        heat = 0.08 * mx.roll(noise, n // 4, 1) * low
        water = 1.5e-4 * mx.roll(noise, n // 5, 0) * low
        self.state = [*wind, heat, water]
        mx.eval(self.state)

    def thermals(self, rng, box_m, end_s, cluster_m):
        """Thermals that start in turn around one centre: turrets of different ages."""
        self.across = self.mx.array((np.arange(self.cells) + 0.5).astype("f4") * self.step_m)
        self.box_m, self.plumes = box_m, []
        for i in range(9):
            angle = rng.uniform(0, 2 * np.pi)
            away = cluster_m * np.sqrt(rng.uniform(0, 1))
            begin = rng.uniform(0, end_s * 0.6) if i else 0
            x, y = box_m / 2 + away * np.cos(angle), box_m / 2 + away * np.sin(angle)
            radius = rng.uniform(0.28, 0.55) * cluster_m
            self.plumes.append(
                (x, y, radius, begin, begin + rng.uniform(420, 900), rng.uniform(0.7, 1.3))
            )
        self.ground = self.column(np.exp(-self.z / 120.0) * (self.z > 20))

    def heating(self, t):
        total, half = 0, self.box_m / 2
        for x, y, radius, begin, end, strength in self.plumes:
            if begin < t < end:
                dx = ((self.across - x + half) % self.box_m) - half
                dy = ((self.across - y + half) % self.box_m) - half
                square = (dx * dx).reshape(-1, 1, 1) + (dy * dy).reshape(1, -1, 1)
                total = total + strength * self.mx.exp(-square / (2 * radius * radius))
        return total


def simulate(folder, cells=CELLS, box_m=BOX_M, end_s=END_S, seed=SEED, cluster_m=CLUSTER_M):
    folder.mkdir(parents=True, exist_ok=True)
    box = Box(cells, box_m, end_s, seed, cluster_m)
    mx, t, steps, due, began = box.mx, 0.0, 0, 0, time.time()
    while t < end_s:
        speed = float(mx.max(sum(mx.abs(f) for f in box.state[:3])))
        if not np.isfinite(speed):
            raise SystemExit(f"the simulation became unstable at {t:.0f} s")
        dt = min(3.0, 1.1 * box.step_m / max(speed, 2.0))
        flux = box.heating(t) * box.ground * (1 + 0.5 * mx.roll(box.noise, (steps * 3) % cells, 0))
        box.state = box.advance(*box.state, 0.0042 * flux, 3.6e-6 * flux, mx.array(dt))
        mx.eval(box.state)
        t, steps = t + dt, steps + 1
        if t >= due:
            drops = np.array(box.liquid(*box.state[3:]))
            np.save(folder / f"liquid_{due:04}.npy", drops.astype("f2"))
            print(f"{t:5.0f} s, {drops.max() * 1e3:.2f} g/kg, {time.time() - began:.0f} s", flush=True)
            due += 120


def texels(path):
    """Distance to the surface of the cloud, and the share of its water that dry air left."""
    from scipy import ndimage as nd

    q = np.load(path).astype("f4") * 1e3
    cells = q.shape[0]
    q = q[:, :, int(BASE_M / STEP_M) : int(TOP_M / STEP_M)]
    inside = nd.gaussian_filter(np.clip(q / 0.12, 0, 1), 0.6, mode=("wrap", "wrap", "nearest")) > 0.5
    label, _ = nd.label(inside)
    small = np.bincount(label.ravel()) < int(3.5e6 / STEP_M**3)
    small[0] = False
    inside &= ~small[label]
    shift = [int(round(cells / 2 - c)) for c in nd.center_of_mass(inside.any(2))]
    inside, q = np.roll(inside, shift, (0, 1)), np.roll(q, shift, (0, 1))
    away = nd.distance_transform_edt(inside) - nd.distance_transform_edt(~inside)
    away -= 0.5 * np.sign(away)
    away = nd.gaussian_filter(away, 0.7) * STEP_M
    richest = np.maximum.accumulate(
        np.array(
            [
                np.percentile(q[:, :, i][inside[:, :, i]], 97) if inside[:, :, i].sum() > 20 else 0
                for i in range(q.shape[2])
            ]
        )
    )
    water = np.clip(nd.gaussian_filter(q, 0.5) / np.maximum(richest, 0.2), 0, 1) ** (2 / 3)
    cut = slice((cells - WIDTH) // 2, (cells - WIDTH) // 2 + WIDTH)
    away, water = away[cut, cut], water[cut, cut]
    # The cloud must end inside the part that is kept.
    edge = np.minimum(np.arange(WIDTH), WIDTH - 1 - np.arange(WIDTH)) * STEP_M
    wall = np.minimum(edge[:, None], edge[None, :])[:, :, None] - 60.0
    away = np.minimum(away, np.where(away > 0, wall, away))
    away[[0, -1]] = away[:, [0, -1]] = -BAND_M
    away[:, :, -1] = -BAND_M
    both = np.stack([np.clip(away / (2 * BAND_M) + 0.5, 0, 1), water], -1)
    return (both.transpose(2, 1, 0, 3) * 255 + 0.5).astype("u1")


def pack(folder, target):
    """Trims every age to its own height and writes the header that `cumulus.rs` describes."""
    parts, head, first = [], b"", 0
    for age, squat in zip(AGES_S, SQUAT):
        a = texels(folder / f"liquid_{age:04}.npy")
        inside = a[..., 0] > 127
        top = int(np.where(inside.any((1, 2)))[0].max()) + 1
        levels = -(-(top + 7) // 8) * 8
        a = np.concatenate([a, np.zeros((8, *a.shape[1:]), "u1")])[:levels].copy()
        a[-1, ..., 0] = 0
        a[a[..., 0] == 0, 1] = 0
        plan = inside.any(0)
        y, x = np.where(plan)
        middle = (WIDTH - 1) / 2
        reach = float(np.hypot(x - middle, y - middle).max() * STEP_M + 30)
        area = float(plan.sum() * STEP_M * STEP_M)
        head += struct.pack("<2I4f", first, levels, STEP_M * squat, top * STEP_M * squat, area, reach)
        print(f"{age} s: {levels} levels, {area / 1e6:.2f} km2, reach {reach:.0f} m")
        first += levels
        parts.append(a)
    # Channels apart, and differences along a row, compress to half the size.
    planes = np.concatenate(parts).transpose(3, 0, 1, 2)
    raw = np.diff(planes.astype("i2"), axis=3, prepend=0).astype("u1").tobytes()
    count = struct.pack("<2I", WIDTH, len(parts))
    target.write_bytes(b"CUMU" + count + head + struct.pack("<I", len(raw)) + zlib.compress(raw, 9))


def main():
    match sys.argv[1:]:
        case ["simulate", folder]:
            simulate(Path(folder))
        case ["pack", folder, target]:
            pack(Path(folder), Path(target))
        case _:
            raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
