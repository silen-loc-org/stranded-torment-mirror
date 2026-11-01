"""Rig and animate the procedural heroine models for Torment.

The heroine scripts build a pile of separate rigid mesh parts, which makes them
ideal for lightweight object-to-bone parenting rather than skinning.  This
module:

* pulls head/hair/face parts toward the neck so the silhouettes read as adult
  proportions instead of chibi figurines;
* creates a compact humanoid armature (hips, spine, chest, neck, head, arms and
  legs);
* parents every part to the matching bone while preserving its world transform;
* writes Idle, Attack and Hit actions and exports them as glTF clips.

The game's renderer plays those clips with AnimationMixer.  Keeping the rig
object-based means no skin weights, no vertex-group bookkeeping, and the
existing procedural material/part names stay intact.
"""

import math
import re

import bpy
from mathutils import Vector

# Explicit joint positions in Blender space (Z up, model faces -Y).
ANATOMY = {
    "Aislinn": {
        "hips": ((0, 0, 0.88), (0, 0, 1.04)),
        "spine": ((0, 0, 1.04), (0, 0, 1.22)),
        "chest": ((0, 0, 1.22), (0, 0, 1.34)),
        "neck": ((0, 0, 1.34), (0, 0, 1.4)),
        "head": ((0, 0, 1.4), (0, 0, 1.72)),
        "upper_arm.L": ((0.195, 0, 1.245), (0.29, -0.08, 1.055)),
        "forearm.L": ((0.29, -0.08, 1.055), (0.07, -0.3, 1.15)),
        "hand.L": ((0.07, -0.3, 1.15), (0.07, -0.37, 1.15)),
        "upper_arm.R": ((-0.195, 0, 1.245), (-0.29, -0.08, 1.055)),
        "forearm.R": ((-0.29, -0.08, 1.055), (-0.07, -0.3, 1.15)),
        "hand.R": ((-0.07, -0.3, 1.15), (-0.07, -0.37, 1.15)),
        "thigh.L": ((-0.072, -0.005, 0.88), (-0.076, -0.016, 0.46)),
        "calf.L": ((-0.076, -0.016, 0.46), (-0.076, -0.03, 0.1)),
        "foot.L": ((-0.076, -0.03, 0.1), (-0.076, -0.15, 0.03)),
        "thigh.R": ((0.072, -0.005, 0.88), (0.076, -0.016, 0.46)),
        "calf.R": ((0.076, -0.016, 0.46), (0.076, -0.03, 0.1)),
        "foot.R": ((0.076, -0.03, 0.1), (0.076, -0.15, 0.03)),
    },
    "Finella": {
        "hips": ((0, 0, 0.86), (0, 0, 1.02)),
        "spine": ((0, 0, 1.02), (0, 0, 1.2)),
        "chest": ((0, 0, 1.2), (0, 0, 1.345)),
        "neck": ((0, 0, 1.345), (0, 0, 1.41)),
        "head": ((0, 0, 1.41), (0, 0, 1.74)),
        "upper_arm.R": ((-0.2, -0.01, 1.25), (-0.32, -0.15, 1.08)),
        "forearm.R": ((-0.32, -0.15, 1.08), (-0.3, -0.36, 1.04)),
        "hand.R": ((-0.3, -0.36, 1.04), (-0.3, -0.42, 1.03)),
        "upper_arm.L": ((0.2, 0, 1.25), (0.33, 0.06, 1.03)),
        "forearm.L": ((0.33, 0.06, 1.03), (0.275, -0.075, 0.885)),
        "hand.L": ((0.275, -0.075, 0.885), (0.27, -0.13, 0.88)),
        "thigh.R": ((0.082, 0, 0.86), (0.092, -0.11, 0.48)),
        "calf.R": ((0.092, -0.11, 0.48), (0.104, -0.2, 0.1)),
        "foot.R": ((0.104, -0.2, 0.1), (0.104, -0.32, 0.04)),
        "thigh.L": ((-0.082, 0.01, 0.86), (-0.1, 0.09, 0.48)),
        "calf.L": ((-0.1, 0.09, 0.48), (-0.112, 0.18, 0.09)),
        "foot.L": ((-0.112, 0.18, 0.09), (-0.112, 0.06, 0.03)),
    },
    "Atlanta": {
        "hips": ((0, 0, 0.9), (0, 0, 1.08)),
        "spine": ((0, 0, 1.08), (0, 0, 1.26)),
        "chest": ((0, 0, 1.26), (0, 0, 1.41)),
        "neck": ((0, 0, 1.41), (0, 0, 1.47)),
        "head": ((0, 0, 1.47), (0, 0, 1.8)),
        "upper_arm.L": ((0.225, 0, 1.33), (0.36, -0.11, 1.16)),
        "forearm.L": ((0.36, -0.11, 1.16), (0.483, -0.278, 1.02)),
        "hand.L": ((0.483, -0.278, 1.02), (0.49, -0.34, 1.02)),
        "upper_arm.R": ((-0.225, 0, 1.33), (-0.285, 0.01, 1.1)),
        "forearm.R": ((-0.285, 0.01, 1.1), (-0.235, -0.09, 0.93)),
        "hand.R": ((-0.235, -0.09, 0.93), (-0.235, -0.15, 0.92)),
        "thigh.R": ((0.086, 0, 0.9), (0.096, -0.09, 0.49)),
        "calf.R": ((0.096, -0.09, 0.49), (0.108, -0.15, 0.1)),
        "foot.R": ((0.108, -0.15, 0.1), (0.108, -0.27, 0.04)),
        "thigh.L": ((-0.086, 0.01, 0.9), (-0.1, 0.03, 0.49)),
        "calf.L": ((-0.1, 0.03, 0.49), (-0.112, 0.06, 0.1)),
        "foot.L": ((-0.112, 0.06, 0.1), (-0.112, -0.06, 0.04)),
    },
}

# Head wear and facial detail follow the head; shoulders, hands and quivers do not.
HEAD_RE = re.compile(
    r"(Head|Hair|Brow|Eye|Iris|Sclera|Pupil|Lash|Lip|Chin|Ear|Jaw|Cheek|Nose|Bang|Braid|Crown|Antler|Circlet|Stag|Face|Freckle|Catchlight|Hood|Back Lock|Loose Strand)",
    re.I,
)
HEAD_SKIP_RE = re.compile(r"(Arrow|Quiver|Hand|Neck|Neckline|Mantle|Shoulder|Sash)", re.I)


def is_head(name):
    return bool(HEAD_RE.search(name)) and not HEAD_SKIP_RE.search(name)


def side_of(name, default="L"):
    match = re.search(r"\b([LR])\b", name)
    return match.group(1) if match else default


def bone_for(name, character):
    lower = name.lower()
    if "leading dagger" in lower:
        return "hand.R"
    if "reverse dagger" in lower:
        return "hand.L"
    if "hand arrow" in lower:
        return "hand.R"
    if "quiver" in lower:
        return "chest"
    if "recurve bow" in lower or "bowstring" in lower or "bow grip" in lower or "bow tip" in lower or "bow charm" in lower:
        return "hand.L"
    if is_head(name):
        return "head"
    if re.search(r"\bneck\b", lower):
        return "neck"
    side = side_of(name, "L")
    if "upper arm" in lower or ("sleeve" in lower and "tail" not in lower and "drape" not in lower):
        return f"upper_arm.{side}"
    if "forearm" in lower or "bracer" in lower or "sleeve tail" in lower or "drape" in lower or " arm" in lower:
        return f"forearm.{side}"
    if "hand" in lower:
        return f"hand.{side}"
    if "thigh" in lower:
        return f"thigh.{side}"
    if "calf" in lower or "knee guard" in lower or "boot shaft" in lower or "boot cuff" in lower:
        return f"calf.{side}"
    if "foot" in lower or "toe" in lower or "boot lace" in lower or lower.endswith(" boot") or " boot " in lower:
        return f"foot.{side}"
    if any(word in lower for word in ("belt", "buckle", "pouch", "sheath", "hip knife", "skirt", "sash", "dress")):
        return "hips"
    if any(word in lower for word in ("cloak", "cape", "cowl", "bodice", "bust", "tunic", "neckline", "baldric", "mantle", "clasp", "underbust")):
        return "chest"
    if any(word in lower for word in ("water", "mist", "mote", "fog", "blood")):
        return "chest"
    return "chest"


def shrink_head(parts, neck_z, scale=0.82):
    """Scale head/hair vertices around the neck, leaving the body untouched."""
    pivot = Vector((0, 0, neck_z))
    for obj in parts:
        if obj.type != "MESH" or not is_head(obj.name):
            continue
        matrix = obj.matrix_world.copy()
        inverse = matrix.inverted()
        for vertex in obj.data.vertices:
            world = matrix @ vertex.co
            vertex.co = inverse @ (pivot + (world - pivot) * scale)
        obj.data.update()


def create_armature(character):
    anatomy = ANATOMY[character]
    data = bpy.data.armatures.new(f"{character} Armature")
    armature = bpy.data.objects.new(f"{character} Armature", data)
    bpy.context.collection.objects.link(armature)
    bpy.context.view_layer.objects.active = armature
    bpy.ops.object.mode_set(mode="EDIT")

    parents = {
        "hips": "root",
        "spine": "hips",
        "chest": "spine",
        "neck": "chest",
        "head": "neck",
        "upper_arm.L": "chest",
        "forearm.L": "upper_arm.L",
        "hand.L": "forearm.L",
        "upper_arm.R": "chest",
        "forearm.R": "upper_arm.R",
        "hand.R": "forearm.R",
        "thigh.L": "hips",
        "calf.L": "thigh.L",
        "foot.L": "calf.L",
        "thigh.R": "hips",
        "calf.R": "thigh.R",
        "foot.R": "calf.R",
    }

    root = data.edit_bones.new("root")
    root.head = (0, 0, 0)
    root.tail = (0, 0, 0.2)
    for name, (head, tail) in anatomy.items():
        bone = data.edit_bones.new(name)
        bone.head = head
        bone.tail = tail
        parent = parents.get(name)
        if parent:
            bone.parent = data.edit_bones[parent]

    bpy.ops.object.mode_set(mode="OBJECT")
    return armature


def parent_parts(root, armature):
    for part in list(root.children):
        if part.type != "MESH":
            continue
        world = part.matrix_world.copy()
        bone = bone_for(part.name, root.name)
        part.parent = armature
        part.parent_type = "BONE"
        part.parent_bone = bone
        part.matrix_world = world


def key_pose(armature, action, frame, pose):
    armature.animation_data.action = action
    bpy.context.scene.frame_set(frame)
    for name, rotation in pose.items():
        bone = armature.pose.bones.get(name)
        if not bone:
            continue
        bone.rotation_mode = "XYZ"
        bone.rotation_euler = rotation
        bone.keyframe_insert("rotation_euler", frame=frame)


def make_action(armature, name, frames):
    action = bpy.data.actions.new(name)
    action.use_fake_user = True
    for frame, pose in frames:
        key_pose(armature, action, frame, pose)
    return action


def animate(armature, character):
    armature.animation_data_create()
    bpy.context.scene.render.fps = 24

    idle_pose = {
        "chest": (0, 0, 0),
        "neck": (0, 0, 0),
        "head": (0, 0, 0),
        "upper_arm.L": (0, 0, 0),
        "upper_arm.R": (0, 0, 0),
    }
    idle_mid = {
        "chest": (0.025, 0, 0.02),
        "neck": (-0.012, 0, -0.01),
        "head": (0.015, 0, -0.03),
        "upper_arm.L": (0.03, 0, 0.025),
        "upper_arm.R": (-0.028, 0, -0.02),
    }
    make_action(armature, "Idle", [(1, idle_pose), (30, idle_mid), (60, idle_pose)])

    walk_a = {
        "thigh.L": (0.32, 0, 0),
        "calf.L": (-0.22, 0, 0),
        "thigh.R": (-0.32, 0, 0),
        "calf.R": (0.22, 0, 0),
        "upper_arm.L": (0.12, 0, 0),
        "upper_arm.R": (-0.12, 0, 0),
        "chest": (0, 0, 0.03),
        "head": (0, 0, -0.03),
    }
    walk_b = {
        "thigh.L": (-0.32, 0, 0),
        "calf.L": (0.22, 0, 0),
        "thigh.R": (0.32, 0, 0),
        "calf.R": (-0.22, 0, 0),
        "upper_arm.L": (-0.12, 0, 0),
        "upper_arm.R": (0.12, 0, 0),
        "chest": (0, 0, -0.03),
        "head": (0, 0, 0.03),
    }
    make_action(armature, "Walk", [(1, walk_a), (8, walk_b), (16, walk_a)])

    if character == "Finella":
        attack = {
            "chest": (-0.08, 0, -0.1),
            "head": (-0.04, 0, -0.08),
            "upper_arm.R": (-0.85, 0.25, 0.1),
            "forearm.R": (-0.45, 0, 0),
            "upper_arm.L": (0.1, 0, 0),
        }
    elif character == "Atlanta":
        attack = {
            "chest": (-0.06, 0.12, 0),
            "head": (-0.03, 0.08, 0),
            "upper_arm.L": (-0.38, 0.1, 0),
            "forearm.L": (-0.22, 0, 0),
            "upper_arm.R": (0.05, 0, 0),
        }
    else:
        attack = {
            "chest": (-0.1, 0, 0),
            "head": (-0.05, 0, 0),
            "upper_arm.L": (-0.6, 0, 0.1),
            "forearm.L": (-0.35, 0, 0),
            "upper_arm.R": (-0.6, 0, -0.1),
            "forearm.R": (-0.35, 0, 0),
        }
    rest = {name: (0, 0, 0) for name in attack}
    make_action(armature, "Attack", [(1, rest), (7, attack), (16, rest)])

    hit = {
        "chest": (0.14, 0, 0),
        "neck": (0.1, 0, 0),
        "head": (0.12, 0, 0),
        "upper_arm.L": (0.12, 0, 0),
        "upper_arm.R": (0.12, 0, 0),
    }
    hit_rest = {name: (0, 0, 0) for name in hit}
    make_action(armature, "Hit", [(1, hit_rest), (4, hit), (12, hit_rest)])


def rig_character(root, character):
    anatomy = ANATOMY[character]
    neck_z = anatomy["neck"][1][2]
    shrink_head(list(root.children), neck_z)
    armature = create_armature(character)
    parent_parts(root, armature)
    armature.parent = root
    animate(armature, character)
    return armature
