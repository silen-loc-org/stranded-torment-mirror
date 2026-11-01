"""Reusable procedural building blocks for Torment's authored heroine GLBs.

Each heroine script imports these helpers so bodies, faces, cloth, and weapons
are built from the same vocabulary and export through the same pipeline. Run a
heroine script under Blender, for example:

    blender -b --factory-startup -P tools/blender/finella.py -- \
      --out assets/models/finella.glb
"""

import math

import bmesh
import bpy
from mathutils import Vector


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


def box(name, location, size, mat, *, rotation=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=location, rotation=rotation)
    obj = bpy.context.object
    obj.name = name
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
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


def group(parts, name):
    """Parent every part under one empty root the game can clone and scale."""
    root = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(root)
    for part in parts:
        part.parent = root
    return root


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
