"""Export the current Blender scene to a GLB for Torment.

Run Blender headless with this script after `--`, so Blender's own arguments
stay separate from ours:

    blender -b path/to/model.blend -P tools/blender/export_glb.py -- \
      --out assets/models/my-prop.glb

Only the scene is exported (not cameras or lights by default), with modifiers
applied and Blender's Z-up space converted to glTF's Y-up space. The game's
`GLTFLoader` can then load it like any bundled model, and
`bun scripts/shot.js models` shows it in the gallery.
"""

import argparse
import sys
from pathlib import Path

import bpy


def export_scene(
    out,
    *,
    use_selection=False,
    apply_modifiers=True,
    animations=False,
    cameras=False,
    animation_mode="ACTIONS",
):
    """Write the active scene to a GLB and print a one-line summary."""
    out = Path(out).expanduser().resolve()
    out.parent.mkdir(parents=True, exist_ok=True)

    meshes = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
    if not meshes:
        raise SystemExit("Nothing to export: the scene has no mesh objects.")

    export_options = {
        "filepath": str(out),
        "export_format": "GLB",
        "use_selection": use_selection,
        "export_apply": apply_modifiers,
        "export_yup": True,
        "export_animations": animations,
        "export_cameras": cameras,
        "export_lights": cameras,
        "export_materials": "EXPORT",
        "export_image_format": "AUTO",
    }
    if animations:
        export_options["export_animation_mode"] = animation_mode
        export_options["export_anim_single_armature"] = True
    bpy.ops.export_scene.gltf(**export_options)

    triangles = 0
    for obj in meshes:
        obj.data.calc_loop_triangles()
        triangles += len(obj.data.loop_triangles)

    print(
        f"Exported {out} "
        f"({len(meshes)} mesh{'es' if len(meshes) != 1 else ''}, "
        f"{triangles} triangles, {out.stat().st_size / 1024:.1f} KiB)"
    )
    return out


def main(argv):
    parser = argparse.ArgumentParser(description="Export a Blender scene to GLB.")
    parser.add_argument("--out", required=True, help="destination .glb path")
    parser.add_argument(
        "--select",
        action="store_true",
        help="export only selected objects instead of the whole scene",
    )
    parser.add_argument(
        "--no-apply",
        action="store_true",
        help="keep modifiers unapplied (applied by default)",
    )
    parser.add_argument(
        "--animations",
        action="store_true",
        help="include actions and NLA strips (off by default)",
    )
    parser.add_argument(
        "--cameras",
        action="store_true",
        help="include cameras and lights (off by default)",
    )
    args = parser.parse_args(argv)
    export_scene(
        args.out,
        use_selection=args.select,
        apply_modifiers=not args.no_apply,
        animations=args.animations,
        cameras=args.cameras,
    )


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
