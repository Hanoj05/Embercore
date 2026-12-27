"""Rendert den PC aus modell/pc.py von vielen Seiten.
Aufruf (Linux, Blender als Flatpak): siehe README. Ergebnis je Blickwinkel: grund_NN.png (Rechner ohne Licht, freigestellt)
und licht_NN.png (nur die Leuchten: Rot = Kühlblock, Grün = Lüfter, Blau = RAM). `packen.py` macht daraus modell/pc.dat."""
import math, os, runpy, sys
import bpy
from mathutils import Vector

args = sys.argv[sys.argv.index("--") + 1:]
out, size, samples = args[0], int(args[1]), int(args[2])
runpy.run_path(os.path.join(os.path.dirname(os.path.abspath(__file__)), "pc.py"), run_name="__main__")
FRAMES, STEP = 25, 3.0
wanted = [int(a) for a in args[3].split(",")] if len(args) > 3 else range(FRAMES)

scene = bpy.context.scene
faces = sum(len(o.data.polygons) for o in scene.objects if o.type == "MESH")
low = Vector([min((o.matrix_world @ Vector(c))[i] for o in scene.objects if o.type == "MESH" for c in o.bound_box) for i in range(3)])
high = Vector([max((o.matrix_world @ Vector(c))[i] for o in scene.objects if o.type == "MESH" for c in o.bound_box) for i in range(3)])
print("MASSE", [round(v, 2) for v in low], [round(v, 2) for v in high], "Flächen", faces)

scene.render.engine = "CYCLES"
prefs = bpy.context.preferences.addons["cycles"].preferences
# Fünftes Argument „cpu“: wenn die Grafikkarte belegt ist, mit halber Kernzahl auf dem Prozessor rechnen
if args[4:] == ["cpu"]: scene.render.threads_mode, scene.render.threads = "FIXED", max(1, os.cpu_count() // 2)
for kind in () if args[4:] == ["cpu"] else ("OPTIX", "CUDA"):
    try:
        prefs.compute_device_type = kind
        prefs.get_devices()
        cards = [d for d in prefs.devices if d.type == kind]
        if cards:
            for d in prefs.devices: d.use = d.type == kind
            scene.cycles.device = "GPU"
            print("RECHNET AUF", cards[0].name, kind)
            break
    except TypeError:
        pass
scene.cycles.samples = samples
scene.cycles.use_denoising = True
scene.cycles.max_bounces, scene.cycles.transparent_max_bounces = 8, 24
scene.render.resolution_x = scene.render.resolution_y = size
scene.render.image_settings.file_format = "PNG"


def principled(name, color, rough):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    return m


# Glas ohne Lichtbrechung: klar, mit schwacher Spiegelung, auch im freigestellten Bild durchsichtig
glass = bpy.data.materials["GLASS"]
glass.use_nodes = True
nodes, links = glass.node_tree.nodes, glass.node_tree.links
nodes.clear()
end, mix = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeMixShader")
clear, shine, edge = nodes.new("ShaderNodeBsdfTransparent"), nodes.new("ShaderNodeBsdfGlossy"), nodes.new("ShaderNodeLayerWeight")
clear.inputs[0].default_value = (0.93, 0.94, 0.94, 1)
shine.inputs["Roughness"].default_value = 0.02
edge.inputs["Blend"].default_value = 0.12
links.new(edge.outputs["Fresnel"], mix.inputs[0])
links.new(clear.outputs[0], mix.inputs[1])
links.new(shine.outputs[0], mix.inputs[2])
links.new(mix.outputs[0], end.inputs[0])

# Kanal, sichtbare Helligkeit und Strahlkraft auf die Umgebung. Getrennt, damit die Leuchten Zeichnung behalten und das
# Gehäuse trotzdem kräftig angestrahlt wird.
LEDS = {"LED_AIO": ((1, 0, 0), 0.75, 90), "LED_FANS": ((0, 1, 0), 0.62, 32), "LED_RAM": ((0, 0, 1), 0.9, 150)}
glow = {}
for name, (color, seen, power) in LEDS.items():
    tree = bpy.data.materials[name].node_tree
    lit = tree.nodes["Principled BSDF"]
    lit.inputs["Base Color"].default_value = (0.2, 0.2, 0.21, 1)  # ausgeschaltet nur ein matter grauer Streuer
    lit.inputs["Transmission Weight"].default_value = 0
    lit.inputs["Emission Color"].default_value = (*color, 1)
    path, facing = tree.nodes.new("ShaderNodeLightPath"), tree.nodes.new("ShaderNodeLayerWeight")
    pick, view, glow[name] = tree.nodes.new("ShaderNodeMix"), tree.nodes.new("ShaderNodeMapRange"), tree.nodes.new("ShaderNodeMath")
    view.inputs["To Min"].default_value, view.inputs["To Max"].default_value = seen, seen * 0.45
    pick.inputs[2].default_value = power
    glow[name].operation = "MULTIPLY"
    tree.links.new(facing.outputs["Facing"], view.inputs["Value"])
    tree.links.new(path.outputs["Is Camera Ray"], pick.inputs[0])
    tree.links.new(view.outputs[0], pick.inputs[3])
    tree.links.new(pick.outputs[0], glow[name].inputs[0])
    tree.links.new(glow[name].outputs[0], lit.inputs["Emission Strength"])

bpy.ops.mesh.primitive_plane_add(size=80, location=(0, 0, 0))
floor = bpy.context.object
floor.data.materials.append(principled("BODEN", (0.09, 0.09, 0.09), 0.32))


def area(name, at, size, power, color):
    data = bpy.data.lights.new(name, "AREA")
    data.shape, data.size, data.size_y, data.energy, data.color = "RECTANGLE", size[0], size[1], power, color
    lamp = bpy.data.objects.new(name, data)
    lamp.location = at
    lamp.rotation_euler = (Vector((0, 0, 2.4)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(lamp)
    return lamp


# Studiolicht: groß und weich von links oben, Kante von hinten, Aufheller von vorn
lamps = [area("Haupt", (-7, -9, 9), (6, 6), 2500, (1, 0.93, 0.84)), area("Kante", (6, 7, 9), (8, 3), 3000, (0.86, 0.93, 1)),
         area("Fuell", (9, -8, 3), (4, 7), 850, (1, 0.96, 0.9)), area("Oben", (0, -2, 11), (7, 4), 900, (1, 0.97, 0.92))]
# Lichtleiste im Gehäuse, sonst versinkt das Innere im Dunkeln
lamps.append(area("Innen", (-0.2, -1.2, 4.35), (3.4, 0.5), 75, (1, 0.96, 0.9)))
for lamp in lamps: lamp.visible_camera = False
lamps[-1].rotation_euler = (math.radians(25), 0, 0)
world = bpy.data.worlds.new("Welt")
scene.world = world
world.use_nodes = True
back = world.node_tree.nodes["Background"]

camera = bpy.data.objects.new("Kamera", bpy.data.cameras.new("Kamera"))
scene.collection.objects.link(camera)
scene.camera = camera
camera.data.lens = 88
target, height, away = Vector((0, 0, 2.3)), math.radians(9), 17.6

for i in wanted:
    turn = math.radians((i - FRAMES // 2) * STEP)
    camera.location = target + Vector((math.sin(turn) * math.cos(height), -math.cos(turn) * math.cos(height), math.sin(height))) * away
    camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()

    # Rechner ohne Licht: freigestellt, der Boden fängt nur den Schatten
    for node in glow.values(): node.inputs[1].default_value = 0
    for lamp in lamps: lamp.hide_render = False
    back.inputs[0].default_value, back.inputs[1].default_value = (0.75, 0.8, 0.9, 1), 0.22
    floor.is_shadow_catcher = True
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
    scene.render.filepath = os.path.join(out, f"grund_{i:02}.png")
    bpy.ops.render.render(write_still=True)

    # Nur die Leuchten, jede Gruppe in ihrem eigenen Farbkanal
    for node in glow.values(): node.inputs[1].default_value = 1
    for lamp in lamps: lamp.hide_render = True
    back.inputs[1].default_value = 0
    floor.is_shadow_catcher = False
    scene.render.film_transparent = False
    scene.render.image_settings.color_mode = "RGB"
    scene.view_settings.view_transform, scene.view_settings.look = "Standard", "None"
    scene.render.filepath = os.path.join(out, f"licht_{i:02}.png")
    bpy.ops.render.render(write_still=True)
