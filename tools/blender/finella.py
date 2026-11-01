"""Build Finella the Assassin as a game-ready GLB.

Lady Finella is a knife in the dark: a hooded leather-clad assassin with a
split tunic, gold buckles, twin curved daggers, and a short braid. She is posed
mid-step, one blade thrust forward and the other reversed behind her. The whole
model is procedural, so it can be rebuilt and tweaked from a terminal.

    blender -b --factory-startup -P tools/blender/finella.py -- \
      --out assets/models/finella.glb

The character is about 1.7 Blender units tall and faces -Y in Blender, which
becomes +Z (towards the game camera) after the glTF Y-up conversion.
"""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from export_glb import export_scene  # noqa: E402  (needs Blender's sys.path)
from rig import rig_character  # noqa: E402  (needs Blender's sys.path)
from hero_parts import (  # noqa: E402  (needs Blender's sys.path)
    box,
    cylinder,
    group,
    limb,
    material,
    mesh_object,
    revolve,
    sphere,
    torus,
    tube,
)

SKIN = (0.82, 0.64, 0.54)
HAIR = (0.10, 0.07, 0.09)
HAIR_SHADE = (0.20, 0.12, 0.11)
LEATHER = (0.14, 0.11, 0.13)
LEATHER_LIGHT = (0.30, 0.23, 0.21)
CLOTH = (0.075, 0.085, 0.115)
CLOTH_DEEP = (0.045, 0.05, 0.07)
GOLD = (0.82, 0.60, 0.22)
STEEL = (0.74, 0.78, 0.84)
BLOOD = (0.55, 0.08, 0.11)
EYE = (0.07, 0.04, 0.04)
IRIS = (0.82, 0.43, 0.10)
LIPS = (0.48, 0.24, 0.26)


def cape(name, mat, *, top_z=1.27, bottom_z=0.42, top_width=0.22, bottom_width=0.29):
    """A ragged, wind-caught cloak hanging behind the shoulders."""
    rows = 9
    cols = 11
    verts = []
    faces = []
    for row in range(rows):
        t = row / (rows - 1)
        width = top_width + (bottom_width - top_width) * t
        for col in range(cols):
            u = col / (cols - 1) * 2 - 1
            x = u * width
            y = 0.10 + 0.19 * t * t + 0.035 * (1 - u * u) * t
            z = top_z + (bottom_z - top_z) * t
            if row == rows - 1:
                # Torn hem: alternating points and notches instead of a hem line.
                tatter = 0.5 + 0.5 * math.sin(u * math.pi * 4.5)
                z += 0.045 * tatter + 0.018 * math.cos(u * math.pi * 7.0) - 0.02
            elif row > 0:
                z += 0.012 * (1 - u * u)
            verts.append((x, y, z))
    for row in range(rows - 1):
        for col in range(cols - 1):
            a = row * cols + col
            faces.append((a, a + 1, a + cols + 1, a + cols))
    obj = mesh_object(name, verts, faces, mat)
    solidify = obj.modifiers.new(f"{name} Thickness", "SOLIDIFY")
    solidify.thickness = 0.012
    solidify.offset = 0.0
    return obj


def dagger(name, hand, direction, length, *, steel, gold, grip):
    """A curved-looking assassin blade built from a hilt, guard, and mesh blade."""
    hand = Vector(hand)
    axis = Vector(direction).normalized()
    pommel = hand - axis * 0.095
    guard = hand + axis * 0.02
    tip = guard + axis * length

    parts = [
        limb(f"{name} Grip", pommel, guard, 0.019, 0.016, grip, vertices=8),
        sphere(f"{name} Pommel", tuple(pommel), 0.025, gold, scale=(1.0, 1.0, 0.9), segments=12, rings=8),
    ]

    across = axis.cross(Vector((0, 0, 1)))
    if across.length < 0.1:
        across = axis.cross(Vector((1, 0, 0)))
    across.normalize()
    center = guard - axis * 0.006
    parts.append(
        limb(
            f"{name} Guard",
            tuple(center - across * 0.062),
            tuple(center + across * 0.062),
            0.014,
            0.014,
            gold,
            vertices=6,
        )
    )

    # A diamond-section blade, widest just past the guard and tapering to a point.
    span = (tip - guard).length
    width = 0.042
    thickness = 0.011
    verts = [
        (width / 2, 0, 0),
        (0, thickness / 2, 0),
        (-width / 2, 0, 0),
        (0, -thickness / 2, 0),
        (width * 0.42, 0, span * 0.68),
        (0, thickness * 0.34, span * 0.68),
        (-width * 0.42, 0, span * 0.68),
        (0, -thickness * 0.34, span * 0.68),
        (0, 0, span),
    ]
    faces = [
        (0, 1, 5, 4),
        (1, 2, 6, 5),
        (2, 3, 7, 6),
        (3, 0, 4, 7),
        (4, 5, 8),
        (5, 6, 8),
        (6, 7, 8),
        (7, 4, 8),
        (0, 3, 2, 1),
    ]
    blade = mesh_object(f"{name} Blade", verts, faces, steel, smooth_shading=False)
    blade.location = guard
    blade.rotation_euler = (tip - guard).to_track_quat("Z", "Y").to_euler()
    parts.append(blade)
    return parts


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)

    skin = material("Finella Skin", SKIN, roughness=0.62)
    hair = material("Finella Hair", HAIR, roughness=0.4)
    hair_shade = material("Finella Hair Shade", HAIR_SHADE, roughness=0.45)
    leather = material("Finella Leather", LEATHER, roughness=0.68)
    leather_light = material("Finella Leather Light", LEATHER_LIGHT, roughness=0.62)
    cloth = material("Finella Cloak", CLOTH, roughness=0.82)
    cloth_deep = material("Finella Cloak Deep", CLOTH_DEEP, roughness=0.86)
    gold = material("Finella Gold", GOLD, metallic=0.8, roughness=0.28)
    steel = material("Finella Steel", STEEL, metallic=0.92, roughness=0.2)
    blood = material(
        "Finella Blood Light",
        BLOOD,
        roughness=0.3,
        emission=(0.7, 0.08, 0.10),
        emission_strength=1.6,
    )
    eye = material("Finella Eyes", EYE, roughness=0.28)
    sclera = material("Finella Sclera", (0.92, 0.93, 0.92), roughness=0.34)
    iris = material(
        "Finella Iris",
        IRIS,
        roughness=0.24,
        emission=(0.45, 0.20, 0.02),
        emission_strength=0.7,
    )
    lips = material("Finella Lips", LIPS, roughness=0.58)

    parts = []

    # Legs: one forward, one trailing, both in fitted leather and tall boots.
    legs = [
        ("R", 1, (0.082, 0.00, 0.86), (0.092, -0.11, 0.48), (0.104, -0.20, 0.10)),
        ("L", -1, (-0.082, 0.01, 0.86), (-0.10, 0.09, 0.48), (-0.112, 0.18, 0.09)),
    ]
    for label, side, hip, knee, ankle in legs:
        hip = Vector(hip)
        knee = Vector(knee)
        ankle = Vector(ankle)
        parts.append(limb(f"Finella Thigh {label}", hip, knee, 0.072, 0.053, leather, vertices=12))
        parts.append(limb(f"Finella Calf {label}", knee, ankle, 0.053, 0.039, leather, vertices=12))
        parts.append(
            sphere(
                f"Finella Knee Guard {label}",
                tuple(knee + Vector((side * 0.008, -0.05, 0.008))),
                0.051,
                leather_light,
                scale=(1.0, 0.55, 0.82),
                segments=16,
                rings=10,
            )
        )
        boot_top = knee.lerp(ankle, 0.32)
        parts.append(
            cylinder(
                f"Finella Boot Cuff {label}",
                tuple(boot_top),
                0.052,
                0.075,
                leather_light,
                vertices=14,
            )
        )
        # The boot shaft closes the gap between calf and foot so the leg reads
        # as one piece down to the sole.
        parts.append(
            cylinder(
                f"Finella Boot Shaft {label}",
                (ankle.x, ankle.y, ankle.z - 0.045),
                0.043,
                0.09,
                leather_light,
                vertices=14,
            )
        )
        parts.append(
            sphere(
                f"Finella Foot {label}",
                (ankle.x, ankle.y - 0.07, 0.042),
                0.06,
                leather_light,
                scale=(0.7, 1.55, 0.52),
                segments=14,
                rings=10,
            )
        )

    # Split leather tunic and a fitted bodice.
    parts.append(
        revolve(
            "Finella Tunic",
            [
                (0.66, 0.205),
                (0.73, 0.195),
                (0.80, 0.180),
                (0.86, 0.168),
            ],
            leather_light,
            y_scale=0.88,
            ripple=0.03,
            wave=0.012,
            thickness=0.011,
        )
    )
    parts.append(
        revolve(
            "Finella Bodice",
            [
                (0.84, 0.172),
                (0.90, 0.156),
                (0.97, 0.136),
                (1.03, 0.140),
                (1.09, 0.154),
                (1.15, 0.170),
                (1.20, 0.180),
                (1.25, 0.176),
                (1.29, 0.150),
                (1.31, 0.117),
            ],
            leather,
            y_scale=0.72,
            ripple=0.012,
            thickness=0.012,
        )
    )
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Finella Bust {'L' if side < 0 else 'R'}",
                (side * 0.062, -0.052, 1.16),
                0.075,
                leather,
                scale=(1.0, 0.86, 0.72),
                segments=18,
                rings=12,
            )
        )

    # Belt, buckle, pouches, and the sheaths at each hip.
    parts.append(torus("Finella Belt", (0, 0, 0.90), 0.158, 0.022, leather_light, major_segments=36))
    parts.append(box("Finella Buckle", (0, -0.137, 0.90), (0.065, 0.025, 0.055), gold))
    parts.append(box("Finella Buckle Inset", (0, -0.152, 0.90), (0.032, 0.012, 0.026), leather))
    for side, label in ((-1, "L"), (1, "R")):
        parts.append(
            sphere(
                f"Finella Pouch {label}",
                (side * 0.145, -0.085, 0.83),
                0.055,
                leather_light,
                scale=(0.85, 0.7, 1.0),
                segments=12,
                rings=8,
            )
        )
        sheath = box(
            f"Finella Sheath {label}",
            (side * 0.14, 0.02, 0.72),
            (0.035, 0.05, 0.24),
            leather_light,
            rotation=(0, side * 0.18, 0),
        )
        parts.append(sheath)
        parts.append(
            sphere(
                f"Finella Sheath Tip {label}",
                (side * 0.158, 0.02, 0.60),
                0.022,
                gold,
                segments=10,
                rings=8,
            )
        )

    # Diagonal baldric with a gold clasp.
    parts.append(
        tube(
            "Finella Baldric",
            [
                (-0.155, -0.095, 1.275),
                (-0.045, -0.142, 1.17),
                (0.065, -0.136, 1.07),
                (0.155, -0.088, 0.98),
            ],
            [0.016, 0.015, 0.014, 0.013],
            leather_light,
            sides=6,
        )
    )
    parts.append(sphere("Finella Clasp", (0.02, -0.146, 1.115), 0.026, gold, segments=12, rings=8))

    # One spiked shoulder guard on her leading side.
    parts.append(
        sphere(
            "Finella Shoulder Guard",
            (-0.205, -0.005, 1.265),
            0.095,
            leather_light,
            scale=(1.05, 1.15, 0.62),
            segments=18,
            rings=12,
        )
    )
    parts.append(
        limb(
            "Finella Shoulder Ridge",
            (-0.245, -0.005, 1.285),
            (-0.30, -0.005, 1.34),
            0.02,
            0.004,
            gold,
            vertices=6,
        )
    )

    # The ragged cloak, its hood, and a draped cowl.
    parts.append(cape("Finella Cloak", cloth))
    cowl = revolve(
        "Finella Cowl",
        [(1.24, 0.178), (1.285, 0.162), (1.325, 0.132)],
        cloth,
        y_scale=0.9,
        thickness=0.012,
    )
    cowl.location.y = 0.012
    parts.append(cowl)
    parts.append(
        sphere(
            "Finella Hood",
            (0, 0.072, 1.535),
            0.145,
            cloth,
            scale=(1.06, 1.05, 1.05),
            segments=28,
            rings=18,
        )
    )
    parts.append(
        limb(
            "Finella Hood Tip",
            (0, 0.12, 1.63),
            (0, 0.245, 1.70),
            0.052,
            0.004,
            cloth_deep,
            vertices=8,
        )
    )
    parts.append(
        tube(
            "Finella Hood Rim",
            [
                (-0.122, -0.058, 1.438),
                (-0.136, -0.052, 1.528),
                (-0.085, -0.064, 1.603),
                (0, -0.058, 1.632),
                (0.085, -0.064, 1.603),
                (0.136, -0.052, 1.528),
                (0.122, -0.058, 1.438),
            ],
            [0.009, 0.011, 0.011, 0.011, 0.011, 0.011, 0.009],
            cloth_deep,
            sides=5,
        )
    )
    parts.append(
        sphere("Finella Cloak Clasp", (0, 0.205, 1.275), 0.034, gold, scale=(1.5, 0.4, 1.0), segments=12, rings=8)
    )

    # Neck and an angular, watchful face.
    parts.append(cylinder("Finella Neck", (0, 0, 1.345), 0.04, 0.11, skin, vertices=20))
    parts.append(sphere("Finella Head", (0, -0.005, 1.485), 0.109, skin, scale=(1.0, 0.97, 1.16)))
    parts.append(sphere("Finella Jaw", (0, -0.018, 1.415), 0.088, skin, scale=(0.91, 0.94, 0.76), segments=20, rings=14))
    parts.append(sphere("Finella Chin", (0, -0.084, 1.389), 0.029, skin, scale=(1.02, 0.85, 0.95), segments=14, rings=10))
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Finella Ear {'L' if side < 0 else 'R'}",
                (side * 0.11, -0.002, 1.465),
                0.028,
                skin,
                scale=(0.4, 0.78, 1.08),
                segments=12,
                rings=8,
            )
        )

    for side in (-1, 1):
        label = "L" if side < 0 else "R"
        parts.append(
            sphere(
                f"Finella Sclera {label}",
                (side * 0.044, -0.111, 1.487),
                0.023,
                sclera,
                scale=(1.3, 0.5, 0.82),
                segments=16,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Finella Iris {label}",
                (side * 0.044, -0.124, 1.487),
                0.013,
                iris,
                scale=(1.0, 0.35, 1.0),
                segments=14,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Finella Pupil {label}",
                (side * 0.044, -0.129, 1.487),
                0.006,
                eye,
                scale=(1.0, 0.35, 1.0),
                segments=10,
                rings=8,
            )
        )
        parts.append(
            sphere(
                f"Finella Catchlight {label}",
                (side * 0.048, -0.132, 1.491),
                0.0028,
                gold,
                segments=8,
                rings=6,
            )
        )
        parts.append(
            sphere(
                f"Finella Lash {label}",
                (side * 0.044, -0.121, 1.502),
                0.019,
                eye,
                scale=(1.3, 0.28, 0.2),
                segments=14,
                rings=8,
            )
        )
        parts.append(
            tube(
                f"Finella Brow {label}",
                [
                    (side * 0.016, -0.115, 1.521),
                    (side * 0.046, -0.121, 1.527),
                    (side * 0.077, -0.109, 1.515),
                ],
                [0.005, 0.0045, 0.0018],
                hair_shade,
                sides=5,
            )
        )

    parts.append(
        tube(
            "Finella Nose",
            [(0, -0.105, 1.505), (0, -0.121, 1.473), (0, -0.128, 1.459)],
            [0.01, 0.008, 0.006],
            skin,
            sides=7,
        )
    )
    parts.append(sphere("Finella Nose Tip", (0, -0.13, 1.455), 0.013, skin, scale=(1.2, 0.9, 0.8), segments=12, rings=8))
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Finella Upper Lip {'L' if side < 0 else 'R'}",
                (side * 0.009, -0.119, 1.421),
                0.0085,
                lips,
                scale=(1.0, 0.32, 0.34),
                segments=12,
                rings=8,
            )
        )
    parts.append(sphere("Finella Lower Lip", (0, -0.121, 1.413), 0.0125, lips, scale=(1.25, 0.38, 0.4), segments=14, rings=10))

    # Hair under the hood: a crown, swept bangs, and a braid over one shoulder.
    parts.append(sphere("Finella Hair Crown", (0, 0.012, 1.55), 0.124, hair, scale=(1.03, 1.0, 1.0)))
    for side, label in ((-1, "L"), (1, "R")):
        parts.append(
            tube(
                f"Finella Bangs {label}",
                [
                    (side * 0.02, -0.09, 1.578),
                    (side * 0.06, -0.114, 1.545),
                    (side * 0.098, -0.104, 1.495),
                    (side * 0.12, -0.07, 1.435),
                ],
                [0.014, 0.013, 0.008, 0.002],
                hair,
                sides=6,
            )
        )
    # The braid falls over her left shoulder instead of crossing the chest like
    # a strap; it stays outside the cloak so the silhouette reads as hair.
    parts.append(
        tube(
            "Finella Braid",
            [
                (0.10, 0.01, 1.545),
                (0.145, -0.015, 1.47),
                (0.175, -0.045, 1.36),
                (0.19, -0.07, 1.24),
                (0.185, -0.085, 1.13),
                (0.17, -0.09, 1.04),
            ],
            [0.024, 0.022, 0.019, 0.015, 0.009, 0.003],
            hair_shade,
            sides=7,
        )
    )
    parts.append(torus("Finella Braid Band", (0.105, 0.005, 1.535), 0.026, 0.007, gold, major_segments=20))

    # Arms: leading blade thrust forward, reverse grip trailing low.
    right = {
        "shoulder": (-0.20, -0.01, 1.25),
        "elbow": (-0.32, -0.15, 1.08),
        "hand": (-0.30, -0.36, 1.04),
    }
    left = {
        "shoulder": (0.20, 0.0, 1.25),
        "elbow": (0.33, 0.06, 1.03),
        "hand": (0.275, -0.075, 0.885),
    }
    for label, arm in (("R", right), ("L", left)):
        shoulder = Vector(arm["shoulder"])
        elbow = Vector(arm["elbow"])
        hand = Vector(arm["hand"])
        parts.append(
            limb(f"Finella Upper Arm {label}", shoulder, elbow, 0.073, 0.05, leather, vertices=12)
        )
        parts.append(
            limb(f"Finella Forearm {label}", elbow, hand, 0.05, 0.036, leather_light, vertices=10)
        )
        parts.append(
            sphere(
                f"Finella Hand {label}",
                tuple(hand),
                0.044,
                skin,
                scale=(1.1, 1.35, 0.7),
                segments=14,
                rings=10,
            )
        )
    parts.extend(
        dagger(
            "Finella Leading Dagger",
            right["hand"],
            (-0.36, -1.0, -0.16),
            0.46,
            steel=steel,
            gold=gold,
            grip=leather,
        )
    )
    parts.extend(
        dagger(
            "Finella Reverse Dagger",
            left["hand"],
            (0.16, -0.18, -1.0),
            0.4,
            steel=steel,
            gold=gold,
            grip=leather,
        )
    )
    for label, arm in (("R", right), ("L", left)):
        elbow = Vector(arm["elbow"])
        parts.append(
            tube(
                f"Finella Sleeve Tail {label}",
                [tuple(elbow), (elbow.x + (0.02 if label == "L" else -0.02), elbow.y + 0.04, elbow.z - 0.16)],
                [0.04, 0.006],
                cloth,
                sides=6,
            )
        )

    # A few drops of blood-red light hang around the blades.
    for index, (x, y, z, size) in enumerate(
        [
            (-0.40, -0.56, 1.10, 0.013),
            (-0.28, -0.60, 0.99, 0.01),
            (-0.52, -0.46, 1.02, 0.009),
            (0.30, -0.13, 0.80, 0.011),
            (0.25, -0.16, 0.73, 0.008),
            (0.14, -0.20, 1.02, 0.007),
        ]
    ):
        parts.append(sphere(f"Finella Blood Mote {index + 1}", (x, y, z), size, blood, segments=10, rings=8))

    return group(parts, "Finella")


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    root = build()
    rig_character(root, "Finella")
    export_scene(args.out, animations=True)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
