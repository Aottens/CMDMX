#!/usr/bin/env python3
"""Writes the CMDMXVIZ run's test MVR (VIS-47): `make-viz-plot.py <out.mvr>`.

Written for this project (no licence question), laid out as Vectorworks writes an MVR 1.6: a deck, two trusses and
a tower as glTF scene objects, a speaker in 3DS only (CMDMXVIZ skips it), four RGBW pars on the front truss tilted
30 degrees toward the back, and two GDTF movers with a glTF head on the back truss, all on universe 9.
"""
import io
import json
import math
import struct
import sys
import zipfile
from pathlib import Path

GDTF = Path(__file__).resolve().parent.parent / "gdtf"
PAR = "Colourmotion Test@Test RGBW Par.gdtf"
MOVER = "Colourmotion Test@Viz Test Mover.gdtf"


def glb(lo, hi):
    """A box from `lo` to `hi` in glTF's axes (metres, y up) as a .glb."""
    xs, ys, zs = zip(lo, hi)
    pos = [(x, y, z) for x in xs for y in ys for z in zs]  # index = 4x + 2y + z
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    idx = [i for a, b, c, d in quads for i in (a, b, c, a, c, d)]
    vbytes = b"".join(struct.pack("<3f", *p) for p in pos)
    ibytes = struct.pack(f"<{len(idx)}H", *idx)
    data = vbytes + ibytes
    data += b"\0" * (-len(data) % 4)
    doc = {
        "asset": {"version": "2.0", "generator": "CMDMX make-viz-plot.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "buffers": [{"byteLength": len(data)}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": len(vbytes), "target": 34962},
            {"buffer": 0, "byteOffset": len(vbytes), "byteLength": len(ibytes), "target": 34963},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3", "min": list(lo), "max": list(hi)},
            {"bufferView": 1, "componentType": 5123, "count": len(idx), "type": "SCALAR"},
        ],
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    body = struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(data), 0x004E4942) + data
    return struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body


def plan_box(w, d, h, z0=0.0):
    """A plan box w wide (x, centred), d deep (y from 0 back), h high (z from z0 up), in glTF's axes."""
    return glb((-w / 2, z0, -d), (w / 2, z0 + h, 0.0))


def matrix(x, y, z, tilt=0.0):
    """MVR's {u}{v}{w}{o}: PLN-33's tilt about the fixture's own x, the place in millimetres."""
    s, c = math.sin(math.radians(tilt)), math.cos(math.radians(tilt))
    rows = [(1, 0, 0), (0, c, s), (0, -s, c), (x * 1000, y * 1000, z * 1000)]
    return "".join("{%s}" % ",".join(f"{v:.6f}" for v in r) for r in rows)


def obj(tag, name, n, m, geometry):
    return (
        f'<{tag} name="{name}" uuid="B0000000-0000-4000-8000-{n:012}"><Matrix>{m}</Matrix>'
        f'<Geometries><Geometry3D fileName="{geometry}"/></Geometries></{tag}>'
    )


def fixture(name, n, spec, mode, address, m):
    return (
        f'<Fixture name="{name}" uuid="A0000000-0000-4000-8000-{n:012}"><Matrix>{m}</Matrix>'
        f"<GDTFSpec>{spec}</GDTFSpec><GDTFMode>{mode}</GDTFMode><Focus/><CastShadow>false</CastShadow>"
        f'<Addresses><Address break="0">{address}</Address></Addresses><FixtureID>{n}</FixtureID>'
        f"<UnitNumber>{n}</UnitNumber></Fixture>"
    )


def gdtf(folder, extra=()):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
        z.write(GDTF / folder / "description.xml", "description.xml")
        for name, data in extra:
            z.writestr(name, data)
    return out.getvalue()


def main(out):
    rigging = [
        obj("SceneObject", "Stage deck", 1, matrix(0, 0, -1), "deck.glb"),
        obj("Truss", "Front truss", 2, matrix(0, 0.5, 4.5), "truss.glb"),
        obj("Truss", "Back truss", 3, matrix(0, 4.5, 4.5), "truss.glb"),
        obj("Support", "Tower L", 4, matrix(-5.3, 0.5, 0), "tower.glb"),
        obj("SceneObject", "Speaker L", 5, matrix(-6, -0.5, 0), "speaker.3ds"),
    ]
    pars = [fixture(f"Par {i + 1}", i + 1, PAR, "6ch", f"9.{1 + 6 * i}", matrix(x, 0.5, 4.3, 30))
            for i, x in enumerate((-3, -1, 1, 3))]
    movers = [fixture(f"Mover {i + 1}", 5 + i, MOVER, "Standard", f"9.{31 + 10 * i}", matrix(x, 4.5, 4.25))
              for i, x in enumerate((-2, 2))]
    xml = (
        '<?xml version="1.0" encoding="UTF-8" standalone="no" ?>\n'
        '<GeneralSceneDescription verMajor="1" verMinor="6" provider="Vectorworks" providerVersion="2025">'
        "<UserData/><Scene><Layers>"
        '<Layer name="Rigging" uuid="C0000000-0000-4000-8000-000000000001"><ChildList>'
        + "".join(rigging)
        + '</ChildList></Layer><Layer name="Lighting" uuid="C0000000-0000-4000-8000-000000000002"><ChildList>'
        + "".join(pars + movers)
        + "</ChildList></Layer></Layers></Scene></GeneralSceneDescription>\n"
    )
    files = {
        "GeneralSceneDescription.xml": xml.encode(),
        "deck.glb": plan_box(10, 5, 1),
        "truss.glb": glb((-5, -0.145, -0.145), (5, 0.145, 0.145)),
        "tower.glb": glb((-0.145, 0, -0.145), (0.145, 4.5, 0.145)),
        "speaker.3ds": b"3DS test speaker, never read",
        PAR: gdtf("rgbw-par"),
        # The head's glTF, centred on its geometry (GDTF's frame is the fixture's own).
        MOVER: gdtf("viz-mover", [("models/gltf/head.glb", glb((-0.12, -0.15, -0.12), (0.12, 0.15, 0.12)))]),
    }
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
        for name, data in files.items():
            z.writestr(name, data)


if __name__ == "__main__":
    main(sys.argv[1])
