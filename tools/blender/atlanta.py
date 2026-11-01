"""Build Atlanta the Huntress as a game-ready GLB.

Atlanta is the swift huntress of the wild: tall and sun-browned, in a layered
green tunic and leather hunting gear, with a feathered mantle, a quiver of
arrows, and a tall recurve bow. The whole model is procedural, so it can be
rebuilt and tweaked from a terminal.

    blender -b --factory-startup -P tools/blender/atlanta.py -- \
      --out assets/models/atlanta.glb

The character is about 1.8 Blender units tall and faces -Y in Blender, which
becomes +Z (towards the game camera) after the glTF Y-up conversion.
"""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Quaternion, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from export_glb import export_scene  # noqa: E402  (needs Blender's sys.path)
from rig import rig_character  # noqa: E402  (needs Blender's sys.path)
from hero_parts import (  # noqa: E402  (needs Blender's sys.path)
    box,
    cone,
    cylinder,
    group,
    limb,
    material,
    revolve,
    sphere,
    torus,
    tube,
)

SKIN = (0.79, 0.60, 0.46)
SKIN_SHADE = (0.64, 0.45, 0.34)
HAIR = (0.35, 0.20, 0.11)
HAIR_LIGHT = (0.56, 0.35, 0.17)
HAIR_SHADE = (0.22, 0.12, 0.07)
TUNIC = (0.17, 0.31, 0.20)
TUNIC_DARK = (0.09, 0.19, 0.12)
LEATHER = (0.29, 0.19, 0.12)
LEATHER_LIGHT = (0.43, 0.30, 0.18)
BRONZE = (0.72, 0.49, 0.22)
FEATHER = (0.86, 0.80, 0.64)
FEATHER_SHADE = (0.63, 0.56, 0.43)
WOOD = (0.42, 0.25, 0.12)
STRING = (0.86, 0.84, 0.72)
EYE = (0.05, 0.08, 0.05)
IRIS = (0.17, 0.46, 0.26)
LIPS = (0.53, 0.32, 0.29)


def feather(name, base, direction, length, width, mat):
    """A broad, flattened feather, built as an oriented ellipsoid."""
    base = Vector(base)
    axis = Vector(direction).normalized()
    obj = sphere(
        name,
        tuple(base + axis * (length / 2)),
        1.0,
        mat,
        scale=(width / 2, width * 0.16, length / 2),
        segments=14,
        rings=10,
    )
    obj.rotation_euler = axis.to_track_quat("Z", "Y").to_euler()
    return obj


def arrow(name, start, end, *, shaft, bronze, fletch):
    """A slim arrow with a bronze head and a feather fletching."""
    start = Vector(start)
    end = Vector(end)
    axis = (end - start).normalized()
    parts = [
        limb(f"{name} Shaft", start, end, 0.0055, 0.0055, shaft, vertices=5),
        cone(
            f"{name} Head",
            tuple(end + axis * 0.045),
            0.018,
            0.002,
            0.09,
            bronze,
            vertices=6,
            rotation=tuple(axis.to_track_quat("Z", "Y").to_euler()),
        ),
    ]
    for index, spin in enumerate((0, 2.1, 4.2)):
        across = axis.cross(Vector((0, 0, 1)))
        if across.length < 0.1:
            across = axis.cross(Vector((1, 0, 0)))
        across.normalize()
        side = Quaternion(axis, spin) @ across
        parts.append(
            feather(
                f"{name} Fletch {index + 1}",
                tuple(start + axis * 0.02 + side * 0.007),
                tuple(axis * 0.8 + side * 0.35),
                0.075,
                0.026,
                fletch,
            )
        )
    return parts


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)

    skin = material("Atlanta Skin", SKIN, roughness=0.6)
    skin_shade = material("Atlanta Skin Shade", SKIN_SHADE, roughness=0.64)
    hair = material("Atlanta Hair", HAIR, roughness=0.42)
    hair_light = material("Atlanta Hair Light", HAIR_LIGHT, roughness=0.46)
    hair_shade = material("Atlanta Hair Shade", HAIR_SHADE, roughness=0.44)
    tunic = material("Atlanta Tunic", TUNIC, roughness=0.74)
    tunic_dark = material("Atlanta Tunic Dark", TUNIC_DARK, roughness=0.8)
    leather = material("Atlanta Leather", LEATHER, roughness=0.68)
    leather_light = material("Atlanta Leather Light", LEATHER_LIGHT, roughness=0.62)
    bronze = material("Atlanta Bronze", BRONZE, metallic=0.78, roughness=0.3)
    feather_mat = material("Atlanta Feather", FEATHER, roughness=0.58)
    feather_shade = material("Atlanta Feather Shade", FEATHER_SHADE, roughness=0.64)
    wood = material("Atlanta Bow Wood", WOOD, roughness=0.46)
    string = material("Atlanta Bowstring", STRING, roughness=0.7)
    eye = material("Atlanta Eyes", EYE, roughness=0.28)
    sclera = material("Atlanta Sclera", (0.93, 0.94, 0.92), roughness=0.34)
    iris = material(
        "Atlanta Iris",
        IRIS,
        roughness=0.24,
        emission=(0.04, 0.16, 0.07),
        emission_strength=0.55,
    )
    lips = material("Atlanta Lips", LIPS, roughness=0.58)

    parts = []

    # Long legs, laced boots, and a slightly staggered hunting stance.
    legs = [
        ("R", 1, (0.086, 0.00, 0.90), (0.096, -0.09, 0.49), (0.108, -0.15, 0.10)),
        ("L", -1, (-0.086, 0.01, 0.90), (-0.10, 0.03, 0.49), (-0.112, 0.06, 0.10)),
    ]
    for label, side, hip, knee, ankle in legs:
        hip = Vector(hip)
        knee = Vector(knee)
        ankle = Vector(ankle)
        parts.append(limb(f"Atlanta Thigh {label}", hip, knee, 0.074, 0.052, skin, vertices=12))
        parts.append(limb(f"Atlanta Calf {label}", knee, ankle, 0.052, 0.037, leather, vertices=12))
        boot = knee.lerp(ankle, 0.46)
        parts.append(
            cylinder(f"Atlanta Boot {label}", tuple(boot), 0.058, 0.26, leather, vertices=14)
        )
        for lace in range(3):
            point = boot.lerp(knee, 0.12 + lace * 0.14)
            parts.append(
                tube(
                    f"Atlanta Boot Lace {label} {lace + 1}",
                    [
                        (point.x - 0.056, point.y - 0.02, point.z),
                        (point.x, point.y - 0.062, point.z + 0.008),
                        (point.x + 0.056, point.y - 0.02, point.z),
                    ],
                    [0.004, 0.005, 0.004],
                    leather_light,
                    sides=4,
                )
            )
        parts.append(
            sphere(
                f"Atlanta Knee Guard {label}",
                tuple(knee + Vector((side * 0.006, -0.052, 0.01))),
                0.056,
                bronze,
                scale=(1.0, 0.55, 0.82),
                segments=14,
                rings=10,
            )
        )
        # A low boot shaft joins calf and foot; without it the foot floats.
        parts.append(
            cylinder(
                f"Atlanta Boot Shaft {label}",
                (ankle.x, ankle.y, ankle.z - 0.045),
                0.045,
                0.09,
                leather,
                vertices=14,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Foot {label}",
                (ankle.x, ankle.y - 0.075, 0.045),
                0.064,
                leather,
                scale=(0.7, 1.62, 0.52),
                segments=14,
                rings=10,
            )
        )

    # Layered hunting tunic with a split, wind-caught hem.
    parts.append(
        revolve(
            "Atlanta Tunic Skirt",
            [
                (0.62, 0.225),
                (0.70, 0.215),
                (0.79, 0.198),
                (0.87, 0.182),
                (0.94, 0.170),
            ],
            tunic,
            y_scale=0.86,
            ripple=0.035,
            wave=0.02,
            thickness=0.011,
        )
    )
    parts.append(
        revolve(
            "Atlanta Under Skirt",
            [(0.60, 0.205), (0.68, 0.193), (0.78, 0.178)],
            tunic_dark,
            y_scale=0.87,
            ripple=0.02,
            wave=0.01,
            thickness=0.009,
        )
    )
    parts.append(
        revolve(
            "Atlanta Bodice",
            [
                (0.92, 0.172),
                (0.98, 0.155),
                (1.04, 0.142),
                (1.10, 0.148),
                (1.16, 0.164),
                (1.22, 0.180),
                (1.28, 0.188),
                (1.33, 0.184),
                (1.37, 0.155),
                (1.39, 0.118),
            ],
            tunic,
            y_scale=0.72,
            ripple=0.014,
            thickness=0.012,
        )
    )
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Atlanta Bust {'L' if side < 0 else 'R'}",
                (side * 0.064, -0.05, 1.2),
                0.078,
                tunic,
                scale=(1.0, 0.82, 0.7),
                segments=18,
                rings=12,
            )
        )

    # Underbust strap, wide belt, buckle, and a huntress's hip pouch.
    parts.append(torus("Atlanta Underbust", (0, 0, 1.115), 0.158, 0.019, leather, major_segments=36))
    parts.append(torus("Atlanta Belt", (0, 0, 0.945), 0.172, 0.026, leather, major_segments=36))
    parts.append(box("Atlanta Buckle", (0, -0.158, 0.945), (0.075, 0.028, 0.06), bronze))
    parts.append(box("Atlanta Buckle Inset", (0, -0.174, 0.945), (0.038, 0.014, 0.03), leather))
    parts.append(
        sphere(
            "Atlanta Hip Pouch",
            (-0.16, -0.075, 0.86),
            0.06,
            leather_light,
            scale=(0.9, 0.72, 1.05),
            segments=12,
            rings=8,
        )
    )
    parts.append(
        sphere(
            "Atlanta Pouch Flap",
            (-0.16, -0.128, 0.885),
            0.05,
            leather,
            scale=(0.95, 0.3, 0.6),
            segments=12,
            rings=8,
        )
    )
    parts.append(
        limb(
            "Atlanta Hip Knife",
            (-0.185, 0.06, 0.78),
            (-0.175, 0.09, 0.60),
            0.022,
            0.004,
            leather_light,
            vertices=6,
        )
    )

    # Two rows of overlapping feathers drape down over the shoulders and back.
    for layer, (z, count, length, width, spread, phase) in enumerate(
        [
            (1.355, 12, 0.34, 0.09, 0.5, 0),
            (1.315, 10, 0.27, 0.075, 0.62, 17),
        ]
    ):
        for index in range(count):
            angle = math.radians(phase + index * (360 / count))
            if math.radians(215) < angle < math.radians(325):
                continue
            base = (
                math.cos(angle) * 0.19,
                math.sin(angle) * 0.155 + 0.035,
                z,
            )
            direction = (math.cos(angle) * spread, math.sin(angle) * spread, -1.0)
            parts.append(
                feather(
                    f"Atlanta Mantle {layer + 1} Feather {index + 1}",
                    base,
                    direction,
                    length if index % 2 else length + 0.04,
                    width,
                    feather_mat if (index + layer) % 3 else feather_shade,
                )
            )
    parts.append(
        sphere(
            "Atlanta Mantle Clasp",
            (0, -0.135, 1.315),
            0.04,
            bronze,
            scale=(1.3, 0.65, 1.0),
            segments=14,
            rings=10,
        )
    )
    mantle_glass = material(
        "Atlanta Mantle Glass",
        (0.15, 0.55, 0.30),
        roughness=0.22,
        emission=(0.05, 0.25, 0.10),
        emission_strength=0.8,
    )
    parts.append(sphere("Atlanta Mantle Gem", (0, -0.162, 1.315), 0.021, mantle_glass, segments=12, rings=8))

    # A bronze stag brooch with antlers at the breast.
    parts.append(sphere("Atlanta Stag", (0, -0.148, 1.245), 0.026, bronze, scale=(1.0, 0.7, 1.15), segments=12, rings=8))
    for side in (-1, 1):
        parts.append(
            tube(
                f"Atlanta Antler {'L' if side < 0 else 'R'}",
                [
                    (side * 0.012, -0.152, 1.262),
                    (side * 0.04, -0.150, 1.295),
                    (side * 0.07, -0.142, 1.315),
                ],
                [0.008, 0.005, 0.0015],
                bronze,
                sides=4,
            )
        )
        parts.append(
            tube(
                f"Atlanta Antler Tine {'L' if side < 0 else 'R'}",
                [
                    (side * 0.045, -0.149, 1.298),
                    (side * 0.055, -0.145, 1.335),
                ],
                [0.004, 0.0012],
                bronze,
                sides=4,
            )
        )

    # Neck and a sun-browned, freckled face.
    parts.append(cylinder("Atlanta Neck", (0, 0, 1.41), 0.042, 0.12, skin, vertices=20))
    parts.append(sphere("Atlanta Head", (0, -0.005, 1.555), 0.113, skin, scale=(1.0, 0.98, 1.16)))
    parts.append(sphere("Atlanta Jaw", (0, -0.02, 1.483), 0.092, skin, scale=(0.88, 0.92, 0.74), segments=20, rings=14))
    parts.append(sphere("Atlanta Chin", (0, -0.088, 1.456), 0.03, skin, scale=(1.03, 0.86, 0.96), segments=14, rings=10))
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Atlanta Ear {'L' if side < 0 else 'R'}",
                (side * 0.114, -0.002, 1.535),
                0.029,
                skin,
                scale=(0.4, 0.8, 1.1),
                segments=12,
                rings=8,
            )
        )

    for side in (-1, 1):
        label = "L" if side < 0 else "R"
        parts.append(
            sphere(
                f"Atlanta Cheek {label}",
                (side * 0.062, -0.072, 1.512),
                0.038,
                skin_shade,
                scale=(0.82, 0.42, 0.6),
                segments=14,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Sclera {label}",
                (side * 0.046, -0.114, 1.556),
                0.024,
                sclera,
                scale=(1.25, 0.5, 0.84),
                segments=16,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Iris {label}",
                (side * 0.046, -0.127, 1.556),
                0.0135,
                iris,
                scale=(1.0, 0.35, 1.0),
                segments=14,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Pupil {label}",
                (side * 0.046, -0.132, 1.556),
                0.0062,
                eye,
                scale=(1.0, 0.35, 1.0),
                segments=10,
                rings=8,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Catchlight {label}",
                (side * 0.05, -0.135, 1.561),
                0.003,
                sclera,
                segments=8,
                rings=6,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Lash {label}",
                (side * 0.046, -0.124, 1.572),
                0.019,
                eye,
                scale=(1.32, 0.26, 0.17),
                segments=14,
                rings=8,
            )
        )
        parts.append(
            tube(
                f"Atlanta Brow {label}",
                [
                    (side * 0.018, -0.118, 1.592),
                    (side * 0.048, -0.124, 1.598),
                    (side * 0.08, -0.112, 1.586),
                ],
                [0.0055, 0.005, 0.0018],
                hair_light,
                sides=5,
            )
        )

    # Freckles across the nose and cheeks.
    for index, (x, z) in enumerate(
        [(-0.052, 1.523), (-0.03, 1.532), (0.032, 1.531), (0.056, 1.522), (-0.012, 1.515), (0.014, 1.512)]
    ):
        parts.append(
            sphere(f"Atlanta Freckle {index + 1}", (x, -0.124, z), 0.0035, skin_shade, segments=6, rings=4)
        )

    parts.append(
        tube(
            "Atlanta Nose",
            [(0, -0.108, 1.574), (0, -0.125, 1.541), (0, -0.132, 1.526)],
            [0.01, 0.008, 0.006],
            skin,
            sides=7,
        )
    )
    parts.append(sphere("Atlanta Nose Tip", (0, -0.134, 1.522), 0.013, skin, scale=(1.2, 0.9, 0.8), segments=12, rings=8))
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Atlanta Upper Lip {'L' if side < 0 else 'R'}",
                (side * 0.009, -0.123, 1.488),
                0.009,
                lips,
                scale=(1.0, 0.32, 0.35),
                segments=12,
                rings=8,
            )
        )
    parts.append(sphere("Atlanta Lower Lip", (0, -0.125, 1.480), 0.013, lips, scale=(1.28, 0.38, 0.4), segments=14, rings=10))

    # Hair: a crown, a centre part, loose bangs, and a long braid down her back.
    parts.append(sphere("Atlanta Hair Crown", (0, 0.012, 1.615), 0.132, hair, scale=(1.02, 1.04, 1.02)))
    parts.append(torus("Atlanta Circlet", (0, 0.0, 1.642), 0.128, 0.008, bronze, major_segments=32))
    parts.append(
        tube(
            "Atlanta Hair Part",
            [
                (0, -0.118, 1.64),
                (0, -0.05, 1.735),
                (0, 0.03, 1.752),
                (0, 0.10, 1.72),
            ],
            [0.004, 0.005, 0.005, 0.002],
            hair_shade,
            sides=5,
        )
    )
    for side, label in ((-1, "L"), (1, "R")):
        parts.append(
            tube(
                f"Atlanta Bangs {label}",
                [
                    (side * 0.03, -0.115, 1.64),
                    (side * 0.072, -0.128, 1.6),
                    (side * 0.108, -0.114, 1.55),
                    (side * 0.127, -0.078, 1.495),
                ],
                [0.016, 0.014, 0.009, 0.002],
                hair,
                sides=6,
            )
        )
    parts.append(
        tube(
            "Atlanta Braid",
            [
                (0, 0.075, 1.64),
                (-0.01, 0.16, 1.56),
                (-0.02, 0.21, 1.40),
                (-0.01, 0.23, 1.22),
                (0.01, 0.235, 1.04),
                (0.03, 0.23, 0.90),
            ],
            [0.042, 0.04, 0.034, 0.026, 0.016, 0.004],
            hair,
            sides=8,
        )
    )
    parts.append(torus("Atlanta Braid Band", (0, 0.14, 1.585), 0.034, 0.009, bronze, major_segments=20))
    for index, (x, z) in enumerate([(-0.1, 1.6), (-0.12, 1.47), (0.1, 1.58)]):
        parts.append(
            tube(
                f"Atlanta Loose Strand {index + 1}",
                [(x * 0.6, -0.06, z), (x, -0.02, z - 0.12), (x * 1.1, 0.02, z - 0.24)],
                [0.014, 0.008, 0.002],
                hair_light,
                sides=5,
            )
        )

    # Arms. The left hand carries the bow; the right rests with an arrow.
    left = {
        "shoulder": (0.225, 0.0, 1.33),
        "elbow": (0.36, -0.11, 1.16),
        "hand": (0.483, -0.278, 1.02),
    }
    right = {
        "shoulder": (-0.225, 0.0, 1.33),
        "elbow": (-0.285, 0.01, 1.10),
        "hand": (-0.235, -0.09, 0.93),
    }
    for label, arm, sleeve in (("L", left, tunic), ("R", right, tunic_dark)):
        shoulder = Vector(arm["shoulder"])
        elbow = Vector(arm["elbow"])
        hand = Vector(arm["hand"])
        parts.append(limb(f"Atlanta Upper Arm {label}", shoulder, elbow, 0.076, 0.05, sleeve, vertices=12))
        parts.append(
            limb(
                f"Atlanta Bracer {label}",
                elbow,
                hand,
                0.052,
                0.039,
                leather_light,
                vertices=10,
            )
        )
        parts.append(
            sphere(
                f"Atlanta Hand {label}",
                tuple(hand),
                0.047,
                skin,
                scale=(1.1, 1.3, 0.72),
                segments=14,
                rings=10,
            )
        )
        parts.append(
            tube(
                f"Atlanta Bracer Lace {label}",
                [(elbow.x, elbow.y - 0.03, elbow.z - 0.06), (hand.x, hand.y - 0.03, hand.z + 0.07)],
                [0.006, 0.004],
                leather,
                sides=4,
            )
        )

    # A tall recurve bow held upright beside her.
    bow_path = [
        (0.475, -0.09, 0.40),
        (0.49, -0.21, 0.60),
        (0.50, -0.29, 0.82),
        (0.49, -0.315, 1.02),
        (0.50, -0.29, 1.22),
        (0.49, -0.21, 1.44),
        (0.478, -0.09, 1.64),
    ]
    parts.append(
        tube(
            "Atlanta Recurve Bow",
            bow_path,
            [0.014, 0.02, 0.024, 0.026, 0.024, 0.02, 0.014],
            wood,
            sides=8,
        )
    )
    parts.append(
        limb(
            "Atlanta Bowstring",
            bow_path[0],
            bow_path[-1],
            0.0035,
            0.0035,
            string,
            vertices=4,
        )
    )
    parts.append(
        cylinder("Atlanta Bow Grip", (0.49, -0.315, 1.02), 0.025, 0.12, leather, vertices=12)
    )
    for index, (z, spin) in enumerate(((0.42, 0.35), (1.62, -0.35))):
        parts.append(
            cone(
                f"Atlanta Bow Tip {index + 1}",
                (0.475, -0.09, z),
                0.02,
                0.002,
                0.09,
                bronze,
                vertices=6,
                rotation=(spin, 0, 0),
            )
        )
    parts.append(feather("Atlanta Bow Charm", (0.475, -0.09, 0.44), (0.1, -0.2, -1.0), 0.13, 0.045, feather_mat))

    # Arrow in her right hand, ready to be nocked.
    parts.extend(
        arrow(
            "Atlanta Hand Arrow",
            (-0.235, -0.09, 0.93),
            (-0.22, -0.42, 0.98),
            shaft=wood,
            bronze=bronze,
            fletch=feather_mat,
        )
    )

    # Quiver on her back with a fan of arrows.
    quiver_base = Vector((-0.16, 0.20, 0.86))
    quiver_top = Vector((0.06, 0.205, 1.38))
    parts.append(limb("Atlanta Quiver", quiver_base, quiver_top, 0.075, 0.083, leather, vertices=14))
    quiver_axis = (quiver_top - quiver_base).normalized()
    parts.append(
        limb(
            "Atlanta Quiver Rim",
            tuple(quiver_top - quiver_axis * 0.018),
            tuple(quiver_top + quiver_axis * 0.018),
            0.088,
            0.088,
            leather_light,
            vertices=14,
        )
    )
    for index in range(5):
        spread = (index - 2) * 0.032
        around = math.cos(index * 1.7) * 0.03
        start = quiver_top + Vector((spread, around, 0.0))
        end = start + Vector((spread * 0.5, 0.02, 0.23))
        parts.extend(
            arrow(
                f"Atlanta Quiver Arrow {index + 1}",
                tuple(start),
                tuple(end),
                shaft=wood,
                bronze=bronze,
                fletch=feather_mat if index % 2 else feather_shade,
            )
        )

    return group(parts, "Atlanta")


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    root = build()
    rig_character(root, "Atlanta")
    export_scene(args.out, animations=True)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
