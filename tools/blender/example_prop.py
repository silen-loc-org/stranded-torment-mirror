"""Build a small Torment prop and export it as a GLB.

This is a template for code-driven modelling: geometry, materials and export
all live in one file, so a model can be rebuilt and re-exported from a
terminal in seconds.

    blender -b --factory-startup -P tools/blender/example_prop.py -- \
      --out /tmp/torment-shard.glb

Then preview it with:

    bunx gltf-transform inspect /tmp/torment-shard.glb
"""

import argparse
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from export_glb import export_scene  # noqa: E402  (needs Blender's sys.path)


def material(name, color, metallic=0.0, roughness=0.6):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*color, 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    return mat


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)

    bpy.ops.wm.read_factory_settings(use_empty=True)

    # Six-sided plinth, matching the width of one battlefield hex.
    bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=0.5, depth=0.12, location=(0, 0, 0.06))
    plinth = bpy.context.object
    plinth.name = "Shard Base"
    plinth.data.materials.append(material("Slate", (0.16, 0.14, 0.2), roughness=0.85))

    # A leaning crystal, the readable silhouette of a Torment shard.
    bpy.ops.mesh.primitive_cone_add(
        vertices=6, radius1=0.22, radius2=0.02, depth=1.1, location=(0, 0, 0.68)
    )
    shard = bpy.context.object
    shard.name = "Shard"
    shard.rotation_euler = (0.12, -0.18, 0.3)
    shard.data.materials.append(
        material("Torment Glass", (0.36, 0.08, 0.52), metallic=0.1, roughness=0.25)
    )

    export_scene(args.out)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
