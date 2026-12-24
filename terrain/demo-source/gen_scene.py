# Writes the terrain pack's demo scene (BSN) and the three.js demo's placement table from one list.
import math, sys
TUNNEL = dict(pos=(18.71, 19.9, -2.9), rot_y=0.0644, scale=0.3)
MOUTHS = {
    "WestMouth": ((-51.6, 17.0, -12.0), [
        ("c", (0.5, 10.0, 1.5), (0.15, 0.3, 1.0), 1.5, 0.85),
        ("a", (-7.8, 2.5, 0.5), (0.4, 1.0, 0.2), 0.9, 0.85),
        ("b", (7.6, 2.8, 0.8), (-0.3, 1.0, 0.4), 2.2, 0.7),
        ("a", (5.5, 7.5, 2.0), (1.0, 0.2, 0.3), 1.2, 0.6),
        ("b", (-6.0, 7.0, 2.0), (0.2, 0.5, 1.0), 2.6, 0.55),
        ("b", (2.0, 12.5, 4.0), (0.1, 1.0, 0.9), 1.4, 0.7),
    ]),
    "EastMouth": ((91.6, 17.0, -12.0), [
        ("c", (-0.5, 10.0, 1.5), (-0.2, 0.4, 1.0), 1.65, 0.85),
        ("b", (-7.6, 2.8, 0.8), (0.3, 1.0, -0.2), 1.1, 0.75),
        ("a", (7.8, 2.5, 0.5), (-0.4, 1.0, 0.1), 2.4, 0.85),
        ("b", (-5.5, 7.5, 2.0), (1.0, 0.3, -0.2), 0.8, 0.55),
        ("a", (6.0, 7.0, 2.0), (0.3, -0.4, 1.0), 1.9, 0.6),
        ("b", (1.0, 13.5, 4.5), (-0.2, 1.0, 0.7), 2.3, 0.6),
    ]),
}
SUN = (0.55, -0.55, 0.6)
CAMERA = ((0.0, 52.0, -140.0), (20.0, 22.0, 0.0))
SKY = (0.58, 0.7, 0.86)
FOG = (0.62, 0.72, 0.85, 350.0, 2200.0)
def f(v): return ("%.4f" % v).rstrip("0").rstrip(".") if "." in "%.4f" % v else "%g" % v
def fl(v):
    s = f(v)
    return s if "." in s else s + ".0"
def norm(a):
    l = math.sqrt(sum(x * x for x in a)); return tuple(round(x / l, 3) for x in a)

bsn = ['''// The terrain pack's demo: its landscape (packs/terrain/demo/, made from its recipe.toml), a sun,
// a sky-coloured background and haze, a camera over the valley, and the tunnel in the cave's two
// mouths at the foot of the cliffs, framed by rocks. Open it with `start_scene =
// "packs/terrain/demo.bsn"` in z3d.toml (the game needs z3d.toml's [terrain] table), or include
// it in a scene: `:"packs/terrain/demo.bsn"`.
#TerrainDemo
Children [
    #Ground
    Terrain { source: "packs/terrain/demo" }
    --
    #Sun
    DirectionalLight { illuminance: 5500.0, shadow_maps_enabled: true }
    Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::new(%s, %s, %s), Vec3::Y)
    --
    #Tunnel
    :"packs/terrain/prefabs/tunnel.bsn"
    Transform::from_xyz(%s, %s, %s).with_rotation(Quat::from_rotation_y(%s)).with_scale(Vec3::splat(%s))''' % (*map(fl, SUN), *map(fl, TUNNEL["pos"]), fl(TUNNEL["rot_y"]), fl(TUNNEL["scale"]))]
ts = []
for name, (at, rocks) in MOUTHS.items():
    lines = ["    --", "    #" + name, "    Transform::from_xyz(%s, %s, %s)" % tuple(map(fl, at)), "    Children ["]
    items = []
    tsr = []
    for kind, p, axis, angle, scale in rocks:
        a = norm(axis)
        items.append('''        :"packs/terrain/prefabs/rock_%s.bsn"
        Transform::from_xyz(%s, %s, %s).with_rotation(Quat::from_axis_angle(Vec3::new(%s, %s, %s), %s)).with_scale(Vec3::splat(%s))''' % (kind, *map(fl, p), *map(fl, a), fl(angle), fl(scale)))
        tsr.append('    { model: "Rock%s", at: [%s], axis: [%s], angle: %s, scale: %s },' % (kind.upper(), ", ".join(map(f, p)), ", ".join(map(f, a)), f(angle), f(scale)))
    lines.append("\n        --\n".join(items))
    lines.append("    ]")
    bsn.append("\n".join(lines))
    ts.append('  { name: "%s", at: [%s], rocks: [\n%s\n  ] },' % (name, ", ".join(map(f, at)), "\n".join("  " + r for r in tsr)))
bsn.append('''    --
    #Camera
    Camera3d
    Camera { clear_color: ClearColorConfig::Custom(Color::srgb(%s, %s, %s)) }
    DistanceFog { color: Color::srgb(%s, %s, %s), falloff: FogFalloff::Linear { start: %s, end: %s } }
    Transform::from_xyz(%s, %s, %s).looking_at(Vec3::new(%s, %s, %s), Vec3::Y)
]
''' % (*map(fl, SKY), *map(fl, FOG), *map(fl, CAMERA[0]), *map(fl, CAMERA[1])))
open(sys.argv[1], "w").write("\n".join(bsn))
open(sys.argv[2], "w").write("const MOUTHS: Mouth[] = [\n" + "\n".join(ts) + "\n];\n")
print("TUNNEL", TUNNEL, "SUN", SUN, "CAMERA", CAMERA)
