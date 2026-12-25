#!/usr/bin/env python3
"""Lays the exported mesh over the photographs through the solved cameras and measures its outline.

The cameras come from design/photo_solution.json and are not refitted to the mesh.
Run: uv run --no-project --python 3.12 --with numpy --with scipy --with pillow --with numba --with usd-core
     python compare_photos.py PHOTOMATCH_DIR REFS P7350_MESH.usda OUT_DIR [photo ...]
P7350_MESH is written by `airframe.py PATH` with that aircraft's spinner; wartime photographs use the package mesh. Beside it lie
stowed_p7350.usda (`airframe.py PATH stowed`) and stowed_wartime.usda (`airframe.py PATH stowed wartime`) for flight with the wheels up.
"""
import json
import pathlib
import re
import sys

import numpy as np
from PIL import Image

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
ORIGIN_S = 2.5  # shape.py
FLYING = {"m08", "m09", "m16", "m17", "w05"}  # wheels up
AIRBORNE = FLYING | {"m10"}  # legs not carrying the aircraft
PRESSED = (0.017, 0.015, 0.043)  # wheel movement under load (outboard, forward, up): solved loaded hub less the unloaded one of m10


def main():
    """Writes <id>_overlay.png and <id>_shaded.png, and prints part by part how far the photo edge lies outside the mesh."""
    sys.path.insert(0, sys.argv[1])
    import photomatch

    refs, mesh_path, out, only = pathlib.Path(sys.argv[2]), sys.argv[3], pathlib.Path(sys.argv[4]), sys.argv[5:]
    out.mkdir(parents=True, exist_ok=True)
    load = lambda path: {k: (v - [0, ORIGIN_S, 0], t) for k, (v, t) in photomatch.load_mesh(path).items()}
    today, wartime = load(mesh_path), load(DESIGN.parent / "usd" / "spitfire2a_airframe.usda")
    raised = {n: load(pathlib.Path(mesh_path).with_name(f"stowed_{n}.usda")) for n in ("p7350", "wartime")}
    solved, report = json.loads((DESIGN / "photo_solution.json").read_text(encoding="utf-8"))["photos"], {}
    for name, shot in solved.items():
        if only and name not in only:
            continue
        image = Image.open(refs / shot["file"]).convert("RGB")
        scale = min(1.0, 3000 / image.width)
        image = image.resize((round(image.width * scale), round(image.height * scale)), Image.LANCZOS)
        cam = {"R": np.array(shot["world_to_camera"]), "eye": np.array(shot["eye_m"]), "k1": 0.0,
               "f": shot["focal_px"] * image.width / shot["size"][0], "c": np.array(image.size) / 2}
        hidden = "Blades|DiscAs"
        seen = {k: m for k, m in (raised["wartime" if name.startswith("w") else "p7350"] if name in FLYING else wartime if name.startswith("w") else today).items() if not re.search(hidden, k)}
        if name not in AIRBORNE:
            for k in [k for k in seen if re.search("/Gear/(Left|Right)(Tyre|Wheel)", k)]:
                side = 1 if "/Right" in k else -1
                seen[k] = (seen[k][0] + [side * PRESSED[0], *PRESSED[1:]], seen[k][1])
        parts, depth, ids, normal = photomatch.render(seen, cam, image.size)
        edges = photomatch.edge_offsets(np.asarray(image.convert("L")), parts, depth, ids, cam, 14)
        report[name] = {k.split("/", 2)[2]: {"n": e["n"], "median_mm": round(e["median_m"] * 1000), "p16_p84_mm": [round(p * e["median_m"] / e["median_px"] * 1000) if e["median_px"] else 0 for p in e["p16_p84_px"]]} for k, e in edges.items()}
        silhouette, inner = photomatch.lines(depth, ids, normal)
        picture = np.asarray(image).copy()
        picture[inner], picture[silhouette] = (255, 220, 0), (0, 255, 255)
        Image.fromarray(picture).save(out / f"{name}_overlay.png")
        shade = (50 + 190 * np.clip(normal @ np.array([0.3, 0.45, 0.84]) * 0.5 + 0.5, 0, 1)) * (ids >= 0)
        Image.fromarray(shade.astype(np.uint8)).save(out / f"{name}_shaded.png")
        print(name, " ".join(f"{k}:{e['median_mm']:+d}" for k, e in sorted(report[name].items(), key=lambda q: -q[1]["n"])[:14]))
    with open(out / "edges.json", "w", encoding="utf-8", newline="\n") as handle:
        handle.write(json.dumps(report, indent=1) + "\n")


if __name__ == "__main__":
    main()
