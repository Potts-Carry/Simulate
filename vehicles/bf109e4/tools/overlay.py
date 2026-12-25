"""Draws the exported mesh over photographs with the solved cameras, on the CPU.

Needs the photographs and photomatch.py, which stay outside the repository:
  uv run --no-project --python 3.12 --with numpy --with scipy --with pillow --with numba --with usd-core \
      python -B overlay.py REFS OUT [ID[:zoom:x0,y0,x1,y1] ...]
Cyan is the outline, yellow the part edges and creases, red the picks used, green the solved landmark.
"""
import json
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
FILES = {"stbd_side": "4101_museum/stbd_side.jpg", "stbd_front_quarter": "4101_museum/stbd_front_quarter.jpg", "port_front_quarter": "4101_museum/port_front_quarter.jpg",
         "stbd_rear_quarter": "4101_museum/stbd_rear_quarter.jpg", "museum_1990": "4101_museum/1990.jpg", "low_front": "4101_museum/low_front_a.jpg",
         "stbd_low": "4101_museum/stbd_low.jpg", "front_gear": "4101_museum/front_gear.jpg", "dg200_flight": "full/4101_DG200_flight_port_front_low.jpg",
         "dg200_snow": "4101/asisbiz_dg200_01.jpg", "dg200_above": "4101/asisbiz_dg200_02.jpg", "manston": "4101/manston_black12_full.jpg"}
AIRBORNE = ("dg200_flight", "dg200_above", "manston")  # manston: on its belly after the forced landing


def main():
    refs, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    sys.path.insert(0, str(refs.parent.parent))
    import photomatch
    sys.path.insert(0, str(HERE))
    import pose
    import shape
    solved = json.loads((HERE.parent / "design" / "photo_solution.json").read_text(encoding="utf-8"))
    picks = {p["id"]: p["picks"] for p in json.loads((HERE.parent / "design" / "photo_landmarks.json").read_text(encoding="utf-8"))["photos"]}
    layer = HERE.parent / "usd" / "bf109e4_black_12.usda"
    poses = {name: pose.load(layer, state) for name, state in (("parked", pose.PARKED), ("flying", pose.FLYING))}
    cameras = {**solved["photos"], **solved["held_back"]}
    out.mkdir(parents=True, exist_ok=True)
    for ask in sys.argv[3:] or list(FILES):
        key, *crop = ask.split(":")
        shot = cameras[key]
        photo = Image.open(refs / "photos" / FILES[key]).convert("RGB")
        cam = {"R": np.array(shot["world_to_camera"]), "eye": np.array(shot["eye_m"]) + [0, shape.ORIGIN_S, 0], "f": shot["focal_px"], "c": np.array(shot["centre_px"]), "k1": 0.0}
        hide = ("Propeller/Disc",) + (() if key == "front_gear" else ("Propeller/Blade", "Propeller/Root"))
        shown = {k: v for k, v in poses["flying" if key in AIRBORNE else "parked"].items() if not any(h in k for h in hide)}
        zoom, box = 1.0, None
        if crop:
            zoom, box = float(crop[0]), [int(v) for v in crop[1].split(",")]
            photo = photo.crop(box)
            photo = photo.resize((int(photo.width * zoom), int(photo.height * zoom)), Image.LANCZOS)
            cam["f"], cam["c"] = cam["f"] * zoom, (cam["c"] - box[:2]) * zoom
        _, depth, ids, normal = photomatch.render(shown, cam, photo.size)
        outline, crease = photomatch.lines(depth, ids, normal)
        image = np.array(photo)
        image[crease] = (255, 230, 0)
        image[outline] = (0, 255, 255)
        photo = Image.fromarray(image)
        draw = ImageDraw.Draw(photo)
        for name, pick in picks[key].items():
            u, v = (np.array(pick["px"]) - (box[:2] if box else 0)) * zoom
            du, dv = np.array(shot["residual_px_model_minus_photo"][name]) * zoom
            draw.ellipse((u - 4, v - 4, u + 4, v + 4), outline=(255, 0, 0), width=2)
            draw.line((u, v, u + du, v + dv), fill=(0, 255, 0), width=2)
        photo.save(out / f"{key}{'_crop' + crop[1].replace(',', '_') if crop else ''}.jpg", quality=90)
        print(key, photo.size)


if __name__ == "__main__":
    main()
