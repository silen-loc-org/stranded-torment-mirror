"""Build Aislinn the Dreamweaver as a game-ready GLB.

She is the pale dreamweaver of Lake Bala: a thin mist-blue slip dress, bare feet
in the lake mist, long moonlit hair, water tendrils curling around her, and orbs
of mist gathered between her palms. The whole model is procedural so it can be
rebuilt, tweaked, and re-exported from a terminal.

    blender -b --factory-startup -P tools/blender/aislinn.py -- \
      --out assets/models/aislinn.glb

The character is about 1.75 Blender units tall and faces -Y in Blender, which
becomes +Z (towards the game camera) after the glTF Y-up conversion.
"""

import argparse
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from export_glb import export_scene  # noqa: E402  (needs Blender's sys.path)

SKIN = (0.94, 0.84, 0.79)
ROBE = (0.86, 0.92, 0.97)
ROBE_SHADE = (0.70, 0.83, 0.93)
ROBE_DEEP = (0.30, 0.50, 0.68)
HAIR = (0.90, 0.87, 0.76)
HAIR_SHADE = (0.60, 0.70, 0.80)
EYE = (0.04, 0.08, 0.14)
DREAM = (0.55, 0.90, 1.0)
WATER = (0.24, 0.58, 0.76)


def material(name, color, *, metallic=0.0, roughness=0.55, emission=None, emission_strength=0.0, alpha=1.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*color, 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    if emission is not None:
        bsdf.inputs["Emission Color"].default_value = (*emission, 1.0)
        bsdf.inputs["Emission Strength"].default_value = emission_strength
    if alpha < 1.0:
        bsdf.inputs["Alpha"].default_value = alpha
        try:
            mat.blend_method = "BLEND"
        except Exception:  # Blender 5.2 renamed the property
            pass
        try:
            mat.surface_render_method = "BLENDED"
        except Exception:
            pass
    return mat


def smooth(obj):
    for poly in obj.data.polygons:
        poly.use_smooth = True


def sphere(name, location, radius, mat, *, scale=(1, 1, 1), segments=24, rings=16):
    bpy.ops.mesh.primitive_uv_sphere_add(
        segments=segments, ring_count=rings, radius=radius, location=location
    )
    obj = bpy.context.object
    obj.name = name
    obj.scale = scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
    smooth(obj)
    return obj


def cone(name, location, radius_bottom, radius_top, depth, mat, *, vertices=24, rotation=(0, 0, 0)):
    bpy.ops.mesh.primitive_cone_add(
        vertices=vertices,
        radius1=radius_bottom,
        radius2=radius_top,
        depth=depth,
        location=location,
        rotation=rotation,
    )
    obj = bpy.context.object
    obj.name = name
    obj.data.materials.append(mat)
    smooth(obj)
    return obj


def cylinder(name, location, radius, depth, mat, *, vertices=20):
    bpy.ops.mesh.primitive_cylinder_add(
        vertices=vertices, radius=radius, depth=depth, location=location
    )
    obj = bpy.context.object
    obj.name = name
    obj.data.materials.append(mat)
    smooth(obj)
    return obj


def limb(name, start, end, radius_start, radius_end, mat, *, vertices=10):
    """A tapered capsule-ish limb running from start to end."""
    start = Vector(start)
    end = Vector(end)
    direction = end - start
    length = direction.length
    obj = cone(
        name,
        (start + end) / 2,
        radius_start,
        radius_end,
        length,
        mat,
        vertices=vertices,
    )
    obj.rotation_euler = direction.to_track_quat("Z", "Y").to_euler()
    return obj


def torus(name, location, major, minor, mat, *, rotation=(0, 0, 0), major_segments=40, minor_segments=8):
    bpy.ops.mesh.primitive_torus_add(
        major_radius=major,
        minor_radius=minor,
        major_segments=major_segments,
        minor_segments=minor_segments,
        location=location,
        rotation=rotation,
    )
    obj = bpy.context.object
    obj.name = name
    obj.data.materials.append(mat)
    smooth(obj)
    return obj


def mesh_object(name, verts, faces, mat, *, smooth_shading=True):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(mat)
    if smooth_shading:
        smooth(obj)
    return obj


def tube(name, points, radii, mat, *, sides=8):
    """A smooth tapered tube through a polyline, used for hair and water."""
    pts = [Vector(point) for point in points]
    verts = []
    faces = []
    for index, point in enumerate(pts):
        if index == 0:
            tangent = pts[1] - pts[0]
        elif index == len(pts) - 1:
            tangent = pts[-1] - pts[-2]
        else:
            tangent = pts[index + 1] - pts[index - 1]
        rotation = tangent.normalized().to_track_quat("Z", "Y")
        for side in range(sides):
            angle = 2 * math.pi * side / sides
            offset = rotation @ Vector(
                (math.cos(angle) * radii[index], math.sin(angle) * radii[index], 0)
            )
            verts.append(tuple(point + offset))
    for ring in range(len(pts) - 1):
        for side in range(sides):
            a = ring * sides + side
            b = ring * sides + (side + 1) % sides
            c = (ring + 1) * sides + (side + 1) % sides
            d = (ring + 1) * sides + side
            faces.append((a, b, c, d))
    start = len(verts)
    verts.append(tuple(pts[0]))
    for side in range(sides):
        faces.append((start, (side + 1) % sides, side))
    end = len(verts)
    verts.append(tuple(pts[-1]))
    base = (len(pts) - 1) * sides
    for side in range(sides):
        faces.append((end, base + side, base + (side + 1) % sides))
    return mesh_object(name, verts, faces, mat)


def revolve(name, profile, mat, *, cols=48, y_scale=1.0, ripple=0.0, wave=0.0, thickness=0.012):
    """A smooth surface of revolution around Z, with optional water ripples."""
    rows = len(profile)
    verts = []
    faces = []
    for row, (z, radius) in enumerate(profile):
        for col in range(cols):
            angle = 2 * math.pi * col / cols
            scaled = radius * (1 + ripple * math.sin(angle * 6 + row * 0.22))
            verts.append(
                (
                    math.cos(angle) * scaled,
                    math.sin(angle) * scaled * y_scale,
                    z + wave * math.sin(angle * 6 + 0.7) * (row / (rows - 1)) ** 2,
                )
            )
    for row in range(rows - 1):
        for col in range(cols):
            a = row * cols + col
            b = row * cols + (col + 1) % cols
            c = (row + 1) * cols + (col + 1) % cols
            d = (row + 1) * cols + col
            faces.append((a, b, c, d))
    obj = mesh_object(name, verts, faces, mat)
    if thickness:
        solidify = obj.modifiers.new(f"{name} Thickness", "SOLIDIFY")
        solidify.thickness = thickness
        solidify.offset = 0.0
    return obj


def water_skirt(mat, thickness=0.015):
    """A thin, wind-blown slip dress with a rippling mid-calf hem."""
    profile = [
        (0.285, 0.255),
        (0.40, 0.238),
        (0.52, 0.222),
        (0.64, 0.211),
        (0.76, 0.206),
        (0.86, 0.216),
        (0.93, 0.222),
        (0.98, 0.195),
    ]
    return revolve(
        "Aislinn Slip Dress",
        profile,
        mat,
        y_scale=0.94,
        ripple=0.028,
        wave=0.028,
        thickness=thickness,
    )


def torso(mat):
    profile = [
        (0.90, 0.190),
        (0.96, 0.165),
        (1.02, 0.147),
        (1.08, 0.150),
        (1.13, 0.170),
        (1.17, 0.190),
        (1.21, 0.195),
        (1.25, 0.180),
        (1.28, 0.155),
        (1.30, 0.130),
    ]
    return revolve("Aislinn Bodice", profile, mat, y_scale=0.74, thickness=0.012)


def water_tendril(name, mat, *, start, turns, height, radius, phase=0.0):
    points = []
    radii = []
    steps = 28
    for step in range(steps + 1):
        t = step / steps
        angle = start + t * turns * 2 * math.pi
        reach = radius * (1 - 0.20 * t) + 0.025 * math.sin(t * 8 + phase)
        points.append(
            (
                math.cos(angle) * reach,
                math.sin(angle) * reach * 0.85,
                0.06 + t * height,
            )
        )
        radii.append(0.017 * (1 - 0.35 * t))
    return tube(name, points, radii, mat)


def mist_orb(name, center, radius, core, shell, *, puffs=2):
    """A bright core wrapped in a soft, translucent shell of mist."""
    return [
        sphere(f"{name} Core", center, radius * 0.52, core, segments=18, rings=12),
        sphere(f"{name} Shell", center, radius, shell, segments=28, rings=18),
        *[
            sphere(
                f"{name} Wisp {index + 1}",
                (
                    center[0] + math.cos(index * 2.4) * radius * 0.78,
                    center[1] + math.sin(index * 2.4) * radius * 0.5,
                    center[2] + math.sin(index * 3.1) * radius * 0.62,
                ),
                radius * 0.34,
                shell,
                segments=18,
                rings=12,
            )
            for index in range(puffs)
        ],
    ]


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)

    skin = material("Aislinn Skin", SKIN, roughness=0.62)
    robe = material("Aislinn Robe", ROBE, roughness=0.48)
    robe_shade = material("Aislinn Robe Shade", ROBE_SHADE, roughness=0.55)
    robe_deep = material("Aislinn Robe Deep", ROBE_DEEP, roughness=0.6)
    hair = material("Aislinn Hair", HAIR, roughness=0.38)
    hair_shade = material("Aislinn Hair Shade", HAIR_SHADE, roughness=0.42)
    eye = material("Aislinn Eyes", EYE, roughness=0.3)
    sclera = material("Aislinn Sclera", (0.93, 0.95, 0.96), roughness=0.32)
    iris = material(
        "Aislinn Iris",
        (0.06, 0.32, 0.40),
        roughness=0.25,
        emission=(0.03, 0.16, 0.20),
        emission_strength=0.5,
    )
    lips = material("Aislinn Lips", (0.54, 0.35, 0.37), roughness=0.58)
    dream = material(
        "Aislinn Dream Light",
        DREAM,
        roughness=0.2,
        emission=DREAM,
        emission_strength=6.0,
    )
    halo = material(
        "Aislinn Water",
        WATER,
        metallic=0.15,
        roughness=0.12,
        emission=(0.12, 0.40, 0.56),
        emission_strength=0.45,
    )
    mist = material(
        "Aislinn Mist Orb",
        (0.55, 0.84, 1.0),
        roughness=0.2,
        emission=(0.38, 0.78, 1.0),
        emission_strength=1.4,
        alpha=0.34,
    )
    fog = material(
        "Aislinn Fog",
        (0.66, 0.86, 1.0),
        roughness=0.5,
        emission=(0.30, 0.58, 0.72),
        emission_strength=0.35,
        alpha=0.16,
    )

    parts = []

    # Thin slip dress and fitted bodice, shaped to read as a woman at a glance.
    parts.append(water_skirt(robe, thickness=0.015))
    parts.append(torso(robe_shade))

    # Bare legs and feet, as in the origin: she walked out of the lake.
    for side, label in ((-1, "L"), (1, "R")):
        hip = (side * 0.072, -0.005, 0.88)
        knee = (side * 0.076, -0.016, 0.46)
        ankle = (side * 0.076, -0.03, 0.10)
        parts.append(limb(f"Aislinn Thigh {label}", hip, knee, 0.058, 0.043, skin, vertices=10))
        parts.append(limb(f"Aislinn Calf {label}", knee, ankle, 0.043, 0.032, skin, vertices=10))
        parts.append(
            sphere(
                f"Aislinn Foot {label}",
                (side * 0.076, -0.068, 0.045),
                0.058,
                skin,
                scale=(0.68, 1.45, 0.5),
                segments=14,
                rings=10,
            )
        )
        for toe in range(3):
            parts.append(
                sphere(
                    f"Aislinn Toe {label} {toe + 1}",
                    (side * (0.05 + toe * 0.022), -0.142, 0.032),
                    0.018,
                    skin,
                    scale=(0.8, 1.0, 0.55),
                    segments=8,
                    rings=6,
                )
            )

    # Low mist gathering around her ankles.
    for index, (x, y, z, radius) in enumerate(
        [
            (-0.16, -0.10, 0.07, 0.20),
            (0.14, -0.06, 0.06, 0.18),
            (-0.04, 0.14, 0.08, 0.22),
            (0.20, 0.10, 0.05, 0.16),
            (-0.22, 0.04, 0.05, 0.17),
            (0.02, -0.18, 0.09, 0.19),
        ]
    ):
        parts.append(
            sphere(
                f"Aislinn Ground Fog {index + 1}",
                (x, y, z),
                radius,
                fog,
                scale=(1.35, 1.1, 0.3),
                segments=18,
                rings=12,
            )
        )
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Aislinn Bust {'L' if side < 0 else 'R'}",
                (side * 0.067, -0.062, 1.175),
                0.086,
                robe_shade,
                scale=(1.0, 0.95, 0.82),
                segments=18,
                rings=12,
            )
        )
    parts.append(
        torus("Aislinn Sash", (0, 0, 0.985), 0.16, 0.022, robe_deep, major_segments=32)
    )
    parts.append(
        limb("Aislinn Sash Tail", (0, -0.145, 0.98), (0.02, -0.30, 0.55), 0.032, 0.012, robe_deep, vertices=6)
    )
    parts.append(
        tube(
            "Aislinn Neckline",
            [
                (0.125, -0.075, 1.275),
                (0.08, -0.115, 1.245),
                (0.0, -0.145, 1.19),
                (-0.08, -0.115, 1.245),
                (-0.125, -0.075, 1.275),
            ],
            [0.006] * 5,
            halo,
            sides=6,
        )
    )
    parts.append(sphere("Aislinn Neckline Gem", (0, -0.148, 1.185), 0.016, dream, segments=12, rings=8))

    # Bare shoulders and neck above the thin dress.

    # Neck and a clearly feminine face: cheekbones, jaw, eyes, nose and lips.
    parts.append(cylinder("Aislinn Neck", (0, 0, 1.34), 0.042, 0.115, skin, vertices=20))
    parts.append(sphere("Aislinn Head", (0, -0.005, 1.49), 0.112, skin, scale=(1.0, 0.98, 1.18)))
    parts.append(sphere("Aislinn Jaw", (0, -0.018, 1.418), 0.09, skin, scale=(0.92, 0.95, 0.78), segments=20, rings=14))
    parts.append(sphere("Aislinn Chin", (0, -0.085, 1.392), 0.03, skin, scale=(1.05, 0.85, 0.95), segments=14, rings=10))
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Aislinn Ear {'L' if side < 0 else 'R'}",
                (side * 0.113, -0.002, 1.468),
                0.03,
                skin,
                scale=(0.4, 0.8, 1.1),
                segments=12,
                rings=8,
            )
        )

    # Eyes: sclera, teal iris, pupil, catchlight and a soft dark lash line.
    for side in (-1, 1):
        label = "L" if side < 0 else "R"
        parts.append(
            sphere(
                f"Aislinn Sclera {label}",
                (side * 0.046, -0.112, 1.487),
                0.024,
                sclera,
                scale=(1.25, 0.5, 0.85),
                segments=16,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Aislinn Iris {label}",
                (side * 0.046, -0.125, 1.487),
                0.014,
                iris,
                scale=(1.0, 0.35, 1.0),
                segments=14,
                rings=10,
            )
        )
        parts.append(
            sphere(
                f"Aislinn Pupil {label}",
                (side * 0.046, -0.130, 1.487),
                0.0066,
                eye,
                scale=(1.0, 0.35, 1.0),
                segments=10,
                rings=8,
            )
        )
        parts.append(
            sphere(
                f"Aislinn Catchlight {label}",
                (side * 0.051, -0.133, 1.492),
                0.0032,
                dream,
                segments=8,
                rings=6,
            )
        )
        parts.append(
            sphere(
                f"Aislinn Lash {label}",
                (side * 0.046, -0.121, 1.503),
                0.019,
                eye,
                scale=(1.35, 0.25, 0.16),
                segments=14,
                rings=8,
            )
        )
        parts.append(
            tube(
                f"Aislinn Lash Flick {label}",
                [(side * 0.064, -0.118, 1.498), (side * 0.085, -0.112, 1.508)],
                [0.0035, 0.0015],
                eye,
                sides=5,
            )
        )
        parts.append(
            tube(
                f"Aislinn Brow {label}",
                [
                    (side * 0.020, -0.118, 1.523),
                    (side * 0.050, -0.122, 1.528),
                    (side * 0.078, -0.113, 1.518),
                ],
                [0.0045, 0.004, 0.0018],
                hair_shade,
                sides=5,
            )
        )

    # Nose bridge, tip and soft lips.
    parts.append(
        tube(
            "Aislinn Nose Bridge",
            [(0, -0.106, 1.508), (0, -0.122, 1.478), (0, -0.129, 1.462)],
            [0.011, 0.009, 0.007],
            skin,
            sides=7,
        )
    )
    parts.append(sphere("Aislinn Nose Tip", (0, -0.131, 1.458), 0.014, skin, scale=(1.2, 0.9, 0.8), segments=12, rings=8))
    for side in (-1, 1):
        parts.append(
            sphere(
                f"Aislinn Upper Lip {'L' if side < 0 else 'R'}",
                (side * 0.009, -0.120, 1.424),
                0.009,
                lips,
                scale=(1.0, 0.32, 0.36),
                segments=12,
                rings=8,
            )
        )
    parts.append(
        sphere(
            "Aislinn Lower Lip",
            (0, -0.122, 1.416),
            0.013,
            lips,
            scale=(1.25, 0.38, 0.4),
            segments=14,
            rings=10,
        )
    )

    # Hair: a crown, a long fall down the back, bangs, and floating strands.
    parts.append(sphere("Aislinn Hair Crown", (0, 0.02, 1.545), 0.138, hair, scale=(1.04, 1.04, 1.02)))
    parts.append(
        tube(
            "Aislinn Hair Part",
            [(0, -0.112, 1.575), (0, -0.045, 1.635), (0, 0.045, 1.662), (0, 0.125, 1.638)],
            [0.004, 0.004, 0.003, 0.002],
            hair_shade,
            sides=5,
        )
    )
    for side, label in ((-1, "L"), (1, "R")):
        parts.append(
            tube(
                f"Aislinn Bangs {label}",
                [
                    (side * 0.006, -0.086, 1.604),
                    (side * 0.052, -0.108, 1.566),
                    (side * 0.092, -0.104, 1.510),
                    (side * 0.120, -0.080, 1.446),
                ],
                [0.021, 0.019, 0.012, 0.0025],
                hair,
                sides=6,
            )
        )
    hair_paths = [
        [(-0.095, 0.015, 1.53), (-0.16, -0.02, 1.39), (-0.215, 0.01, 1.19), (-0.275, 0.08, 1.02), (-0.31, 0.15, 0.88)],
        [(-0.055, 0.035, 1.55), (-0.10, 0.09, 1.40), (-0.13, 0.17, 1.19), (-0.155, 0.24, 0.99), (-0.18, 0.31, 0.84)],
        [(-0.13, 0.03, 1.50), (-0.195, 0.07, 1.35), (-0.25, 0.13, 1.14), (-0.30, 0.19, 0.96)],
        [(0.0, 0.06, 1.56), (0.01, 0.14, 1.42), (0.02, 0.23, 1.24), (0.03, 0.30, 1.08), (0.04, 0.36, 0.94)],
        [(0.095, 0.015, 1.53), (0.16, -0.02, 1.39), (0.215, 0.01, 1.19), (0.275, 0.08, 1.02), (0.31, 0.15, 0.88)],
        [(0.055, 0.035, 1.55), (0.10, 0.09, 1.40), (0.13, 0.17, 1.19), (0.155, 0.24, 0.99), (0.18, 0.31, 0.84)],
        [(0.13, 0.03, 1.50), (0.195, 0.07, 1.35), (0.25, 0.13, 1.14), (0.30, 0.19, 0.96)],
    ]
    for index, path in enumerate(hair_paths):
        radius = 0.045 if len(path) == 5 else 0.034
        radii = [
            radius * (1 - 0.92 * (step / (len(path) - 1)) ** 0.85)
            for step in range(len(path))
        ]
        parts.append(
            tube(
                f"Aislinn Hair Strand {index + 1}",
                path,
                radii,
                hair_shade if index % 3 == 1 else hair,
                sides=7,
            )
        )

    # Thick locks down the back give the long hair real volume.
    back_paths = [
        [(-0.120, 0.070, 1.58), (-0.150, 0.160, 1.34), (-0.170, 0.250, 1.08), (-0.180, 0.300, 0.86)],
        [(-0.070, 0.085, 1.60), (-0.090, 0.180, 1.38), (-0.100, 0.270, 1.10), (-0.110, 0.320, 0.82)],
        [(-0.024, 0.095, 1.61), (-0.030, 0.200, 1.40), (-0.034, 0.290, 1.12), (-0.038, 0.350, 0.79)],
        [(0.024, 0.095, 1.61), (0.030, 0.200, 1.40), (0.034, 0.290, 1.12), (0.038, 0.350, 0.79)],
        [(0.070, 0.085, 1.60), (0.090, 0.180, 1.38), (0.100, 0.270, 1.10), (0.110, 0.320, 0.82)],
        [(0.120, 0.070, 1.58), (0.150, 0.160, 1.34), (0.170, 0.250, 1.08), (0.180, 0.300, 0.86)],
    ]
    for index, path in enumerate(back_paths):
        radius = 0.050 if index % 2 else 0.044
        radii = [
            radius * (1 - 0.85 * (step / (len(path) - 1)) ** 0.9)
            for step in range(len(path))
        ]
        parts.append(
            tube(
                f"Aislinn Back Lock {index + 1}",
                path,
                radii,
                hair_shade if index % 2 else hair,
                sides=8,
            )
        )

    # Long hair falls freely; no hood or cloak, as in the origin.

    # Both hands rise to gather the mist between them.
    for side, label in ((-1, "L"), (1, "R")):
        shoulder = (side * 0.195, 0.0, 1.245)
        elbow = (side * 0.29, -0.08, 1.055)
        hand = (side * 0.07, -0.30, 1.15)
        parts.append(
            limb(f"Aislinn Sleeve {label}", shoulder, elbow, 0.088, 0.052, robe_shade)
        )
        parts.append(
            tube(
                f"Aislinn Sleeve Drape {label}",
                [
                    (side * 0.29, -0.08, 1.055),
                    (side * 0.325, -0.05, 0.88),
                    (side * 0.30, 0.0, 0.71),
                ],
                [0.07, 0.052, 0.017],
                robe_deep,
            )
        )
        parts.append(
            limb(f"Aislinn Arm {label}", elbow, hand, 0.035, 0.029, skin, vertices=8)
        )
        parts.append(
            sphere(
                f"Aislinn Hand {label}",
                hand,
                0.05,
                skin,
                scale=(1.2, 1.35, 0.65),
                segments=14,
                rings=10,
            )
        )

    # Water coils around her, carrying the mist.
    parts.append(water_tendril("Aislinn Water Coil A", halo, start=2.30, turns=1.15, height=1.15, radius=0.40, phase=0.7))
    parts.append(water_tendril("Aislinn Water Coil B", halo, start=5.55, turns=1.05, height=0.98, radius=0.38, phase=2.1))
    parts.append(water_tendril("Aislinn Water Coil C", halo, start=0.95, turns=0.85, height=0.72, radius=0.43, phase=4.4))

    # Orbs of mist: a bright one gathered between her palms, smaller ones adrift.
    parts.extend(mist_orb("Aislinn Mist Light", (0, -0.33, 1.21), 0.105, dream, mist, puffs=3))
    for index, (center, radius) in enumerate(
        [
            ((-0.36, -0.12, 1.42), 0.062),
            ((0.38, -0.10, 1.30), 0.052),
            ((-0.30, -0.22, 0.94), 0.045),
            ((0.32, -0.24, 0.78), 0.038),
        ]
    ):
        parts.extend(mist_orb(f"Aislinn Mist Orb {index + 1}", center, radius, dream, mist, puffs=1))
    for index, (x, y, z, size) in enumerate(
        [
            (-0.09, -0.33, 1.33, 0.014),
            (0.11, -0.31, 1.31, 0.011),
            (0.02, -0.36, 1.13, 0.009),
            (-0.42, -0.12, 0.35, 0.012),
            (0.40, -0.22, 0.62, 0.015),
            (0.31, 0.33, 0.92, 0.013),
            (-0.34, 0.28, 1.12, 0.011),
            (0.10, -0.41, 0.82, 0.010),
            (-0.14, -0.41, 1.33, 0.012),
        ]
    ):
        parts.append(sphere(f"Aislinn Mote {index + 1}", (x, y, z), size, dream, segments=10, rings=8))

    # Group everything under one root so the renderer can clone and scale it.
    root = bpy.data.objects.new("Aislinn", None)
    bpy.context.collection.objects.link(root)
    for part in parts:
        part.parent = root

    return root


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    build()
    export_scene(args.out)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
