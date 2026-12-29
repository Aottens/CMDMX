#!/usr/bin/env python3
"""Key holder of the USB-MIDI box (HWB-01): ten MX switches side by side, four of them wired. Writes the STL beside it.

An open box, printed with the plate on the bed: no supports. All faces are square, so the shape is a grid of filled and
empty cells and the STL is the faces between them; no CAD program needed.
"""
import struct
from itertools import product
from pathlib import Path

COLS, ROWS, PITCH = 5, 2, 19.05
HOLE = 14.1    # MX cut-out is 14.0; printed holes come out a little small. Too loose or too tight: change this
PLATE = 1.5    # the clips of an MX switch hold on a 1.5 mm plate
EDGE = 4.0     # from the outer grid line to the outside
WALL = 2.4
HEIGHT = 22.0  # 5 mm switch body, 3.3 mm pins and room for the wires
RIB, RIB_DEEP = 1.6, 4.0  # between the switches, against bending of the plate
SLOT, SLOT_HIGH = 14.0, 5.0  # wires out at the back, behind the first two columns

LX, LY = COLS * PITCH + 2 * EDGE, ROWS * PITCH + 2 * EDGE


def box(x0, x1, y0, y1, z0, z1):
    return x0, x1, y0, y1, z0, z1


def shape():
    """(solid boxes, boxes cut out of them); z = 0 is the top of the plate, on the bed."""
    add = [box(0, LX, 0, LY, 0, PLATE), box(0, WALL, 0, LY, 0, HEIGHT), box(LX - WALL, LX, 0, LY, 0, HEIGHT),
           box(0, LX, 0, WALL, 0, HEIGHT), box(0, LX, LY - WALL, LY, 0, HEIGHT)]
    for i in range(1, COLS):
        x = EDGE + i * PITCH
        add.append(box(x - RIB / 2, x + RIB / 2, 0, LY, 0, PLATE + RIB_DEEP))
    for j in range(1, ROWS):
        y = EDGE + j * PITCH
        add.append(box(0, LX, y - RIB / 2, y + RIB / 2, 0, PLATE + RIB_DEEP))
    cut = []
    for i, j in product(range(COLS), range(ROWS)):
        x, y = EDGE + (i + 0.5) * PITCH, EDGE + (j + 0.5) * PITCH
        cut.append(box(x - HOLE / 2, x + HOLE / 2, y - HOLE / 2, y + HOLE / 2, 0, PLATE))
    x = LX - EDGE - PITCH  # mirrored in x: the plate lies face down
    cut.append(box(x - SLOT / 2, x + SLOT / 2, LY - WALL, LY, HEIGHT - SLOT_HIGH, HEIGHT))
    return add, cut


def triangles():
    add, cut = shape()
    axes = [sorted({round(b[2 * a + s], 4) for b in add + cut for s in (0, 1)}) for a in range(3)]
    n = [len(a) - 1 for a in axes]

    def inside(b, p):
        return all(b[2 * a] < p[a] < b[2 * a + 1] for a in range(3))

    full = set()
    for c in product(*map(range, n)):
        p = [(axes[a][c[a]] + axes[a][c[a] + 1]) / 2 for a in range(3)]
        if any(inside(b, p) for b in add) and not any(inside(b, p) for b in cut):
            full.add(c)
    out = []
    for c in full:
        for a, side in product(range(3), (0, 1)):
            nb = list(c)
            nb[a] += 1 if side else -1
            if tuple(nb) in full:
                continue
            u, v = (a + 1) % 3, (a + 2) % 3
            quad = []
            for du, dv in ((0, 0), (1, 0), (1, 1), (0, 1)):
                q = [0.0] * 3
                q[a], q[u], q[v] = axes[a][c[a] + side], axes[u][c[u] + du], axes[v][c[v] + dv]
                quad.append(tuple(q))
            if not side:
                quad.reverse()
            normal = [0.0] * 3
            normal[a] = 1.0 if side else -1.0
            out += [(normal, quad[0], quad[1], quad[2]), (normal, quad[0], quad[2], quad[3])]
    return out


def main():
    tris = triangles()
    edges = {}
    for _, *t in tris:
        for p, q in zip(t, t[1:] + t[:1]):
            edges[p, q] = edges.get((p, q), 0) + 1
    assert all(edges.get((q, p)) == k for (p, q), k in edges.items()), "the surface is not closed"
    path = Path(__file__).with_name("box-toetshouder.stl")
    with path.open("wb") as f:
        f.write(b"CMDMX box key holder (HWB-01)".ljust(80, b" ") + struct.pack("<I", len(tris)))
        for normal, *t in tris:
            f.write(struct.pack("<12fH", *normal, *(x for p in t for x in p), 0))
    print(f"{path.name}: {LX:.1f} x {LY:.1f} x {HEIGHT:.1f} mm, {len(tris)} triangles")


if __name__ == "__main__":
    main()
