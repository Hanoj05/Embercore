def build():
    import bpy
    import bmesh
    import math
    import mathutils
    import random

    V = mathutils.Vector
    M = mathutils.Matrix
    pi = math.pi
    tau = 2.0 * pi
    sin = math.sin
    cos = math.cos
    sqrt = math.sqrt
    atan2 = math.atan2
    rng = random.Random(5903070)
    S = 0.01

    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)

    for name in ("LED_AIO", "LED_FANS", "LED_RAM", "GLASS"):
        old = bpy.data.materials.get(name)
        if old is not None:
            bpy.data.materials.remove(old, do_unlink=True)

    scene = bpy.context.scene
    root = bpy.data.collections.new("PC")
    scene.collection.children.link(root)

    def collection(name):
        c = bpy.data.collections.new(name)
        root.children.link(c)
        return c

    chassis = collection("01 | Chassis and structural steel")
    glazing = collection("02 | Tempered glass and seals")
    ventilation = collection("03 | Perforated panels and filters")
    front_io = collection("04 | Front IO and feet")
    intake = collection("05 | RGB intake assembly")
    exhaust = collection("06 | Rear exhaust")
    tray = collection("07 | Motherboard tray and cable cover")
    board = collection("08 | Motherboard")
    components = collection("09 | Motherboard components")
    memory = collection("10 | Memory")
    cooler = collection("11 | Radiator")
    pump = collection("12 | Pump")
    plumbing = collection("13 | Braided liquid lines")
    graphics = collection("14 | Graphics card")
    wiring = collection("15 | Power and signal cables")
    hidden = collection("16 | Rear chamber")

    def material(name, color, roughness=0.4, metallic=0.0,
                 coat=0.0, transmission=0.0, alpha=1.0, ior=1.5):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        bs = m.node_tree.nodes.get("Principled BSDF")
        if isinstance(color, (float, int)):
            color = (color, color, color)
        bs.inputs["Base Color"].default_value = (*color, 1.0)
        bs.inputs["Roughness"].default_value = roughness
        bs.inputs["Metallic"].default_value = metallic
        bs.inputs["Coat Weight"].default_value = coat
        bs.inputs["Transmission Weight"].default_value = transmission
        bs.inputs["IOR"].default_value = ior
        bs.inputs["Alpha"].default_value = alpha
        bs.inputs["Emission Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        bs.inputs["Emission Strength"].default_value = 0.0
        m.diffuse_color = (*color, alpha)
        return m

    steel = material("Powder coat | graphite black", (0.034, 0.036, 0.041), 0.46, 0.48)
    steel_dark = material("Powder coat | shadow", (0.022, 0.024, 0.028), 0.53, 0.42)
    steel_edge = material("Steel | folded edges", (0.051, 0.054, 0.061), 0.36, 0.65)
    steel_soft = material("Steel | interior charcoal", (0.044, 0.046, 0.052), 0.51, 0.36)
    mesh_mat = material("Steel | microperforation", (0.029, 0.031, 0.035), 0.5, 0.56)
    mesh_light = material("Steel | perforated satin", (0.049, 0.052, 0.058), 0.42, 0.6)
    alu = material("Anodised aluminium | black", (0.045, 0.048, 0.056), 0.31, 0.81)
    alu_mid = material("Anodised aluminium | graphite", (0.077, 0.082, 0.094), 0.32, 0.79)
    alu_light = material("Anodised aluminium | titanium", (0.145, 0.157, 0.175), 0.3, 0.83)
    machined = material("Machined bevels", (0.235, 0.25, 0.27), 0.26, 0.85)
    aluminium = material("Radiator fin aluminium", (0.066, 0.07, 0.076), 0.45, 0.78)
    plastic = material("ABS | satin black", (0.03, 0.032, 0.036), 0.38, 0.07, 0.1)
    plastic2 = material("ABS | graphite", (0.05, 0.053, 0.06), 0.4, 0.09)
    plastic3 = material("ABS | fine textured", (0.025, 0.026, 0.03), 0.55, 0.03)
    glossy = material("ABS | polished trim", (0.022, 0.024, 0.028), 0.21, 0.15, 0.35)
    rubber = material("EPDM rubber", (0.021, 0.023, 0.026), 0.69, 0.0)
    rubber2 = material("Rubber | moulded", (0.032, 0.034, 0.037), 0.55, 0.0)
    blade_black = material("PBT | black fan blades", (0.037, 0.04, 0.044), 0.39, 0.12)
    dark_fin = material("Blackened cooling fins", (0.026, 0.029, 0.034), 0.46, 0.7)
    pcb = material("PCB | midnight solder mask", (0.023, 0.029, 0.034), 0.44, 0.19)
    pcb2 = material("PCB | exposed laminate", (0.047, 0.055, 0.061), 0.46, 0.22)
    trace = material("PCB | buried traces", (0.075, 0.08, 0.082), 0.39, 0.4)
    chip = material("IC | epoxy", (0.023, 0.024, 0.028), 0.54, 0.03)
    ceramic = material("SMD | ceramic", (0.122, 0.119, 0.103), 0.47, 0.18)
    solder = material("Solder | tin", (0.29, 0.305, 0.32), 0.34, 0.83)
    nickel = material("Nickel plated steel", (0.38, 0.405, 0.44), 0.27, 0.88)
    screw_mat = material("Fasteners | gunmetal", (0.099, 0.105, 0.116), 0.3, 0.79)
    screw_dark = material("Fasteners | black zinc", (0.042, 0.045, 0.051), 0.33, 0.75)
    gold = material("Contacts | gold", (0.52, 0.305, 0.08), 0.28, 0.86)
    copper = material("Copper | heat pipes", (0.365, 0.158, 0.065), 0.31, 0.82)
    ink_dark = material("Silkscreen | subdued", (0.184, 0.196, 0.216), 0.43, 0.38)
    usb_blue = material("USB | deep blue insert", (0.024, 0.047, 0.135), 0.42, 0.0)
    glass = material("GLASS", (0.83, 0.88, 0.93), 0.055, 0.0,
                     0.08, 0.85, 0.16, 1.45)
    led_aio = material("LED_AIO", (0.79, 0.84, 0.9), 0.31, 0.0, 0.12, 0.12)
    led_fans = material("LED_FANS", (0.8, 0.845, 0.89), 0.34, 0.0, 0.08, 0.22)
    led_ram = material("LED_RAM", (0.84, 0.87, 0.92), 0.29, 0.0, 0.1, 0.12)

    braid = material("Sleeving | woven black nylon", (0.027, 0.03, 0.035), 0.52, 0.12)
    cable_mat = material("Cable | PET sleeving", (0.027, 0.029, 0.034), 0.51, 0.08)

    def woven_surface(mat, frequency, strength):
        nt = mat.node_tree
        nodes = nt.nodes
        links = nt.links
        bs = nodes.get("Principled BSDF")
        tex = nodes.new("ShaderNodeTexCoord")
        sep = nodes.new("ShaderNodeSeparateXYZ")
        links.new(tex.outputs["UV"], sep.inputs[0])

        def operation(op, a, b=None):
            n = nodes.new("ShaderNodeMath")
            n.operation = op
            if isinstance(a, (int, float)):
                n.inputs[0].default_value = a
            else:
                links.new(a, n.inputs[0])
            if b is not None:
                if isinstance(b, (int, float)):
                    n.inputs[1].default_value = b
                else:
                    links.new(b, n.inputs[1])
            return n.outputs[0]

        u = operation("MULTIPLY", sep.outputs["X"], frequency)
        v = operation("MULTIPLY", sep.outputs["Y"], frequency * 0.82)
        a = operation("SINE", operation("ADD", u, v))
        b = operation("SINE", operation("SUBTRACT", u, v))
        h = operation("MAXIMUM", a, b)
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = strength
        bump.inputs["Distance"].default_value = 0.0014
        links.new(h, bump.inputs["Height"])
        links.new(bump.outputs["Normal"], bs.inputs["Normal"])

    woven_surface(braid, 5.4, 0.44)
    woven_surface(cable_mat, 8.4, 0.26)

    Z = M.Identity(3)
    X = M(((0, 0, 1), (1, 0, 0), (0, 1, 0)))
    Y = M(((1, 0, 0), (0, 0, -1), (0, 1, 0)))
    NZ = M(((1, 0, 0), (0, -1, 0), (0, 0, -1)))
    NX = M(((0, 0, -1), (-1, 0, 0), (0, 1, 0)))
    PY = M(((-1, 0, 0), (0, 0, 1), (0, 1, 0)))

    active = chassis
    origin = V((0, 0, 0))
    orientation = Z.copy()
    mesh_cache = {}

    def space(p=(0, 0, 0), r=None):
        nonlocal origin, orientation
        origin = V(p)
        orientation = Z.copy() if r is None else r.copy()

    def mesh_data(key, name, verts, faces, mat, smooth=None, uvs=None):
        if key is not None:
            k = (key, mat.name)
            if k in mesh_cache:
                return mesh_cache[k]
        data = bpy.data.meshes.new(name)
        data.from_pydata([tuple(V(v) * S) for v in verts], [], faces)
        data.materials.append(mat)
        if smooth is True:
            for poly in data.polygons:
                poly.use_smooth = True
        elif smooth:
            for i in smooth:
                data.polygons[i].use_smooth = True
        if uvs is not None:
            layer = data.uv_layers.new(name="UVMap")
            for poly, coords in zip(data.polygons, uvs):
                for li, uv in zip(poly.loop_indices, coords):
                    layer.data[li].uv = uv
        data.update()
        if key is not None:
            mesh_cache[(key, mat.name)] = data
        return data

    def instance(name, data, p=(0, 0, 0), r=None, bevel=0.0, segments=2):
        obj = bpy.data.objects.new(name, data)
        active.objects.link(obj)
        obj.location = (origin + orientation @ V(p)) * S
        obj.rotation_euler = (orientation @ (r if r is not None else Z)).to_euler()
        if bevel > 0.0:
            modifier = obj.modifiers.new("Edge radii", "BEVEL")
            modifier.width = bevel * S
            modifier.segments = segments
            modifier.limit_method = "ANGLE"
            modifier.angle_limit = math.radians(26.0)
            modifier.use_clamp_overlap = True
            modifier.harden_normals = True
        return obj

    def geometry(name, verts, faces, mat, p=(0, 0, 0), r=None,
                 bevel=0.0, smooth=None, key=None, segments=2, uvs=None):
        data = mesh_data(key, name, verts, faces, mat, smooth, uvs)
        return instance(name, data, p, r, bevel, segments)

    def box(name, p, size, mat, b=0.0, r=None, seg=2):
        a, c, d = (float(q) * 0.5 for q in size)
        verts = [
            (-a, -c, -d), (a, -c, -d), (a, c, -d), (-a, c, -d),
            (-a, -c, d), (a, -c, d), (a, c, d), (-a, c, d)
        ]
        faces = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4),
                 (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
        return geometry(name, verts, faces, mat, p, r, b,
                        key=("box", tuple(round(v, 5) for v in size)), segments=seg)

    def bounds(name, x0, x1, y0, y1, z0, z1, mat, b=0.0):
        return box(name, ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2),
                   (x1 - x0, y1 - y0, z1 - z0), mat, b)

    def signed_area(points):
        return sum(points[i][0] * points[(i + 1) % len(points)][1] -
                   points[(i + 1) % len(points)][0] * points[i][1]
                   for i in range(len(points))) * 0.5

    def extrusion(name, points, thickness, mat, p=(0, 0, 0),
                  r=None, b=0.0, smooth_sides=False, key=None, seg=2):
        points = list(points)
        if signed_area(points) < 0:
            points.reverse()
        n = len(points)
        verts = [(x, y, -thickness / 2) for x, y in points]
        verts += [(x, y, thickness / 2) for x, y in points]
        faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
        for i in range(n):
            j = (i + 1) % n
            faces.append((i, j, j + n, i + n))
        return geometry(name, verts, faces, mat, p, r, b,
                        list(range(2, n + 2)) if smooth_sides else None,
                        key=key, segments=seg)

    def slab(name, points, lo, hi, mat, b=0.0, axis="Z"):
        if axis == "Z":
            r, p = Z, (0, 0, (lo + hi) / 2)
        elif axis == "Y":
            r, p = Y, (0, (lo + hi) / 2, 0)
        else:
            r, p = X, ((lo + hi) / 2, 0, 0)
        return extrusion(name, points, hi - lo, mat, p, r, b)

    def rounded_points(w, h, radius, steps=5):
        radius = min(radius, w * 0.499, h * 0.499)
        points = []
        for cx, cy, a0 in (
            (w / 2 - radius, h / 2 - radius, 0),
            (-w / 2 + radius, h / 2 - radius, pi / 2),
            (-w / 2 + radius, -h / 2 + radius, pi),
            (w / 2 - radius, -h / 2 + radius, 3 * pi / 2)
        ):
            for j in range(steps + 1):
                a = a0 + j * pi / (2 * steps)
                points.append((cx + radius * cos(a), cy + radius * sin(a)))
        return points

    def rounded(name, p, w, h, depth, rad, mat, r=Z, b=0.0, steps=5):
        return extrusion(name, rounded_points(w, h, rad, steps), depth, mat,
                         p, r, b, False,
                         ("rounded", w, h, depth, rad, steps), 2)

    def cylinder(name, p, radius, length, mat, r=Z, b=0.0, n=32):
        points = [(radius * cos(tau * i / n), radius * sin(tau * i / n))
                  for i in range(n)]
        return extrusion(name, points, length, mat, p, r, b, True,
                         ("cylinder", radius, length, n), 2)

    def annular(name, outer, inner, depth, mat, p=(0, 0, 0),
                r=Z, b=0.0, smooth_outer=False, smooth_inner=True, key=None):
        n = len(outer)
        assert len(inner) == n
        verts = []
        for h in (-depth / 2, depth / 2):
            verts.extend((x, y, h) for x, y in outer)
            verts.extend((x, y, h) for x, y in inner)
        faces = []
        smooth = []
        for i in range(n):
            j = (i + 1) % n
            faces.append((i, j, 2 * n + j, 2 * n + i))
            if smooth_outer:
                smooth.append(len(faces) - 1)
            faces.append((n + j, n + i, 3 * n + i, 3 * n + j))
            if smooth_inner:
                smooth.append(len(faces) - 1)
            faces.append((2 * n + i, 2 * n + j, 3 * n + j, 3 * n + i))
            faces.append((j, i, n + i, n + j))
        return geometry(name, verts, faces, mat, p, r, b, smooth, key)

    def ring(name, p, ro, ri, depth, mat, r=Z, b=0.0, n=48):
        outer = [(ro * cos(tau * i / n), ro * sin(tau * i / n)) for i in range(n)]
        inner = [(ri * cos(tau * i / n), ri * sin(tau * i / n)) for i in range(n)]
        return annular(name, outer, inner, depth, mat, p, r, b, True, True,
                       ("ring", ro, ri, depth, n))

    def rounded_ring(name, p, w, h, border, depth, radius, mat, r=Z, b=0.0, steps=6):
        outer = rounded_points(w, h, radius, steps)
        inner = rounded_points(w - 2 * border, h - 2 * border,
                               max(0.3, radius - border), steps)
        return annular(name, outer, inner, depth, mat, p, r, b, False, False,
                       ("rounded_ring", w, h, border, depth, radius, steps))

    def text_label(name, body, p, size, mat, r=Y, angle=0.0,
                   depth=0.055, stretch=1.0, spacing=1.0):
        data = bpy.data.curves.new(name, "FONT")
        data.body = body
        data.align_x = "CENTER"
        data.align_y = "CENTER"
        data.size = size * S
        data.extrude = depth * S
        data.resolution_u = 5
        data.space_character = spacing
        data.materials.append(mat)
        obj = instance(name, data, p, r @ M.Rotation(angle, 3, "Z"))
        obj.scale.x = stretch
        return obj

    def screw(name, p, rad=2.2, r=Y, mat=screw_dark, cross=True):
        p = V(p)
        cylinder(name + " | head", p + r @ V((0, 0, 0.475)),
                 rad, 0.95, mat, r, 0.18, 20)
        if cross:
            for a in (0.0, pi / 2):
                box(name + " | recess", p + r @ V((0, 0, 0.965)),
                    (rad * 1.21, rad * 0.27, 0.055), rubber,
                    0.0, r @ M.Rotation(a + 0.35, 3, "Z"))
        else:
            cylinder(name + " | hex socket", p + r @ V((0, 0, 0.974)),
                     rad * 0.44, 0.06, rubber, r, 0.0, 6)

    def bezier(points, steps=12):
        points = [V(p) for p in points]
        if (len(points) - 1) % 3:
            raise ValueError("A cubic path needs 3n + 1 control points")
        result = []
        for k in range(0, len(points) - 1, 3):
            a, b, c, d = points[k:k + 4]
            for j in range(steps):
                t = j / steps
                u = 1.0 - t
                result.append(a * (u ** 3) + b * (3 * u * u * t) +
                              c * (3 * u * t * t) + d * (t ** 3))
        result.append(points[-1])
        return result

    def tube(name, path, radius, mat, sides=12, uv=False, caps=True):
        points = [V(p) for p in path]
        clean = [points[0]]
        for p in points[1:]:
            if (p - clean[-1]).length > 0.00001:
                clean.append(p)
        points = clean
        n = len(points)
        verts = []
        faces = []
        smooth = []
        uvs = [] if uv else None
        dist = [0.0]
        for i in range(1, n):
            dist.append(dist[-1] + (points[i] - points[i - 1]).length)
        prev = None
        for i, p in enumerate(points):
            tangent = (points[min(i + 1, n - 1)] - points[max(i - 1, 0)]).normalized()
            if prev is None:
                seed = V((0, 0, 1)) if abs(tangent.z) < 0.85 else V((0, 1, 0))
                u = tangent.cross(seed).normalized()
            else:
                u = prev - tangent * prev.dot(tangent)
                if u.length < 1e-6:
                    u = tangent.orthogonal()
                u.normalize()
            v = tangent.cross(u).normalized()
            prev = u.copy()
            for j in range(sides):
                a = tau * j / sides
                verts.append(p + radius * (cos(a) * u + sin(a) * v))
        for i in range(n - 1):
            for j in range(sides):
                k = (j + 1) % sides
                faces.append((i * sides + j, i * sides + k,
                              (i + 1) * sides + k, (i + 1) * sides + j))
                smooth.append(len(faces) - 1)
                if uv:
                    u0 = tau * radius * j / sides
                    u1 = tau * radius * (j + 1) / sides
                    uvs.append(((u0, dist[i]), (u1, dist[i]),
                                (u1, dist[i + 1]), (u0, dist[i + 1])))
        if caps:
            faces.append(tuple(reversed(range(sides))))
            faces.append(tuple(range((n - 1) * sides, n * sides)))
            if uv:
                uvs.append([(0.0, 0.0)] * sides)
                uvs.append([(0.0, 0.0)] * sides)
        return geometry(name, verts, faces, mat, smooth=smooth, uvs=uvs)

    def perforated(name, p, width, height, thickness, pitch, ratio, mat, r=Z):
        nx = max(1, round(width / pitch))
        ny = max(1, round(height / pitch))
        dx = width / nx
        dy = height / ny
        verts = []
        faces = []
        grid = {}
        z0 = -thickness / 2
        z1 = thickness / 2

        def corner(i, j, layer):
            key = (i, j, layer)
            if key not in grid:
                grid[key] = len(verts)
                verts.append((-width / 2 + dx * i, -height / 2 + dy * j,
                              z1 if layer else z0))
            return grid[key]

        for iy in range(ny):
            cy = -height / 2 + (iy + 0.5) * dy
            for ix in range(nx):
                cx = -width / 2 + (ix + 0.5) * dx
                circles = []
                for layer in (0, 1):
                    hole = []
                    for j in range(8):
                        a = -3 * pi / 4 + j * pi / 4
                        hole.append(len(verts))
                        verts.append((cx + dx * ratio * 0.5 * cos(a),
                                      cy + dy * ratio * 0.5 * sin(a),
                                      z1 if layer else z0))
                    circles.append(hole)
                    outer = [corner(ix, iy, layer), corner(ix + 1, iy, layer),
                             corner(ix + 1, iy + 1, layer), corner(ix, iy + 1, layer)]
                    for j in range(4):
                        face = (outer[j], outer[(j + 1) % 4],
                                hole[(2 * j + 2) % 8],
                                hole[(2 * j + 1) % 8], hole[2 * j])
                        faces.append(face if layer else tuple(reversed(face)))
                for j in range(8):
                    k = (j + 1) % 8
                    faces.append((circles[0][k], circles[0][j],
                                  circles[1][j], circles[1][k]))
        perimeter = ([(i, 0) for i in range(nx)] +
                     [(nx, j) for j in range(ny)] +
                     [(i, ny) for i in range(nx, 0, -1)] +
                     [(0, j) for j in range(ny, 0, -1)])
        for i, a in enumerate(perimeter):
            b = perimeter[(i + 1) % len(perimeter)]
            faces.append((corner(*a, 0), corner(*b, 0),
                          corner(*b, 1), corner(*a, 1)))
        return geometry(name, verts, faces, mat, p, r,
                        key=("perforated", width, height, thickness, nx, ny, ratio))

    # All design dimensions below are millimetres.
    # The outer shell is 481 x 315 x 506 mm.
    # The rear chamber begins behind the motherboard tray at y = 45.
    # The diagonal intake plane joins (240.5, 40.5) to (143, 157.5).

    chamfer_length = math.hypot(97.5, 117.0)
    ux = 97.5 / chamfer_length
    uy = -117.0 / chamfer_length
    diagonal = M(((ux, 0, uy), (uy, 0, -ux), (0, 1, 0)))
    diagonal_center = V((191.75, 99.0, 0))

    active = front_io

    foot_profile_l = [(-240.5, 0), (-234, 0), (-211, 7.5),
                      (-198, 26), (-240.5, 26)]
    foot_profile_r = [(198, 26), (211, 7.5), (234, 0),
                      (240.5, 0), (240.5, 26)]
    slab("Rear foot | folded return", foot_profile_l, -157.5, 157.5, steel, 1.25, "Y")
    slab("Front foot | folded return", foot_profile_r, -157.5, 40.5, steel, 1.25, "Y")

    for x, side in ((-236.8, "Rear"), (236.8, "Front")):
        for y in (-132, 13):
            box(side + " | anti-vibration pad", (x, y, 0.85),
                (6.2, 34, 1.7), rubber, 0.6)
    box("Rear chamber | anti-vibration pad", (-236.8, 127, 0.85),
        (6.2, 34, 1.7), rubber, 0.6)

    active = chassis

    bounds("Lower side rail", -240.5, 240.5, -157.5, -146.5, 26, 58, steel, 1.5)
    bounds("Lower rail | inset reveal", -234, 233, -157.35, -156.1,
           26.4, 29.0, steel_dark, 0.45)
    bounds("Lower rear crossmember", -240.5, -221, -146.5, 157.5, 26, 58, steel, 1.25)
    bounds("Lower front crossmember", 219, 240.5, -146.5, 40.5, 26, 58, steel, 1.25)

    slab("Lower chamber | floor",
         [(-221, 5), (219, 5), (219, 40.5), (240.5, 40.5),
          (143, 157.5), (-221, 157.5)], 55, 58, steel, 0.8)
    bounds("Lower chamber | rear skirt", -221, 143, 146, 157.5, 26, 55, steel, 1.0)
    bounds("Floor | front mounting ledge", -221, 219, -146.5, -139.5, 54, 58, steel, 0.7)
    bounds("Floor | inner mounting ledge", -221, 219, -2, 5, 54, 58, steel, 0.7)
    bounds("Floor | left mounting ledge", -221, -212, -139.5, -2, 54, 58, steel, 0.6)
    bounds("Floor | right mounting ledge", 212, 219, -139.5, -2, 54, 58, steel, 0.6)

    for x in (-70, 70):
        box("Floor | empty fan bay divider", (x, -70.75, 55.8),
            (3.4, 137.5, 3.6), steel_dark, 0.55)

    for y in (-136.5, -5.0):
        for x in (-140, 0, 140):
            for dx in (-59, 59):
                rounded("Floor | mounting slot", (x + dx, y, 58.08),
                        8.5, 2.7, 0.16, 1.3, rubber, Z, 0.0, 3)

    active = ventilation
    perforated("Bottom | removable dust screen", (0, -70.75, 33.5),
               424, 137.5, 0.55, 4.7, 0.76, mesh_mat)
    for y in (-141, -0.5):
        box("Bottom | filter carrier", (0, y, 34), (432, 4, 3), plastic3, 0.55)
    for x in (-214, 214):
        box("Bottom | filter carrier", (x, -70.75, 34), (4, 137, 3), plastic3, 0.55)

    active = front_io
    bounds("Front IO | fascia", 237.8, 240.5, -157.5, 40.5, 0, 26, steel, 0.75)
    bounds("Front IO | inset face", 240.0, 240.5, -157.0, 40.0, 26, 57.8, steel, 0.3)
    for y in (-65, -41):
        rounded("USB-A | shell", (240.68, y, 29.5),
                14.2, 6.7, 0.5, 0.85, nickel, X, 0.08, 3)
        rounded("USB-A | recess", (240.98, y, 29.5),
                12.6, 5.2, 0.16, 0.55, rubber, X, 0.0, 3)
        box("USB-A | tongue", (241.08, y, 28.7), (0.12, 10.8, 1.6), usb_blue, 0.05)
        for i in range(4):
            box("USB-A | contact", (241.16, y - 3.75 + i * 2.5, 29.2),
                (0.05, 0.75, 0.4), gold)

    rounded("USB-C | shell", (240.7, -87.5, 29.5),
            9.6, 4.3, 0.55, 2.05, nickel, X, 0.08)
    rounded("USB-C | aperture", (241.01, -87.5, 29.5),
            8.25, 3.05, 0.14, 1.45, rubber, X)
    box("USB-C | tongue", (241.12, -87.5, 29.5), (0.15, 6.5, 0.75), plastic2, 0.05)

    ring("Audio | nickel rim", (240.75, -106, 29.5), 3.15, 2.0, 0.65, nickel, X, 0.12, 32)
    cylinder("Audio | socket", (240.63, -106, 29.5), 1.97, 0.22, rubber, X, 0.0, 24)
    ring("Power | bezel", (240.78, -16.5, 29.5), 8.25, 7.15, 0.7, alu_light, X, 0.12)
    cylinder("Power | push button", (240.88, -16.5, 29.5), 6.9, 0.85, plastic2, X, 0.28, 48)
    ring("Power | engraved symbol", (241.33, -16.5, 29.5),
         2.65, 2.15, 0.09, ink_dark, X, 0.0, 24)
    box("Power | engraved stroke", (241.4, -16.5, 31.7), (0.08, 0.55, 2.7), ink_dark)

    space(diagonal_center, diagonal)
    box("Chamfer | lower fascia", (0, 29, 1.75),
        (chamfer_length, 58, 3.5), steel, 1.1)
    box("Chamfer | lower frame core", (0, 41.5, 7.8),
        (chamfer_length - 4, 27, 8.6), steel_dark, 0.8)
    space()

    active = chassis

    bounds("Rear | edge post", -240.5, -237.5, -157.5, -147, 58, 502, steel, 0.8)
    bounds("Rear | chamber edge post", -240.5, -237.5, 149, 157.5, 58, 502, steel, 0.8)
    bounds("Rear | lower sill", -240.5, -238.5, -147, 149, 58, 109.7, steel, 0.6)
    bounds("Rear | upper sill", -240.5, -238.5, -147, 149, 472, 502, steel, 0.6)
    bounds("Rear | IO vertical stile", -240.5, -238.5, -15.5, -12, 254, 472, steel, 0.4)
    bounds("Rear | IO divider", -240.5, -238.5, 34, 40, 109.7, 472, steel, 0.5)
    bounds("Rear | PCI reinforcement", -240.5, -238.5, -147, 34, 252, 258, steel, 0.55)
    bounds("Rear | slot edge", -240.5, -238.5, -101, -97, 109.7, 252, steel, 0.45)
    bounds("Rear | chamber frame", -240.5, -238.5, 40, 149, 109.7, 220, steel_dark, 0.45)
    bounds("Rear | chamber top wall", -240.5, -238.5, 40, 149, 363, 472, steel, 0.45)
    bounds("Rear | chamber middle brace", -240.5, -238.5, 40, 149, 220, 228, steel, 0.45)

    active = ventilation
    perforated("Rear | exhaust grille", (-239.5, -81.25, 365),
               131.5, 214, 1.55, 5.0, 0.81, mesh_light, X)
    perforated("Rear | lower ventilation", (-239.5, -124, 180.85),
               46, 142.3, 1.55, 5.0, 0.81, mesh_light, X)
    perforated("Rear | upper IO ventilation", (-239.5, 11, 445.5),
               46, 53, 1.55, 5.0, 0.81, mesh_light, X)
    perforated("Rear | cable chamber grille", (-239.5, 94.5, 295.5),
               109, 135, 1.55, 5.2, 0.79, mesh_mat, X)

    active = chassis
    for i in range(7):
        z = 241.84 - 20.32 * i
        if i in (1, 2):
            continue
        box("PCI | folded slot lip", (-237.9, -31.5, z + 9.1),
            (2.1, 131, 2.05), steel_edge, 0.3)
        box("PCI | screw tab", (-237.9, 28.5, z),
            (2.1, 11, 16.15), steel, 0.4)
        active = ventilation
        perforated("PCI | vented blank " + str(i + 1), (-239.15, -37, z),
                   120, 16.15, 1.1, 4.4, 0.72, mesh_light, X)
        active = chassis
        screw("PCI | retention", (-236.8, 28, z), 2.0, X, screw_dark, False)

    bounds("PCI | retention rail", -237.0, -233.2, 33, 40, 109.7, 252, steel, 0.5)

    for y in (-145, -18):
        for z in (301, 404):
            rounded("Rear | fan adjustment track", (-238.4, y, z),
                    3.4, 27, 0.55, 1.65, steel_dark, X, 0.0, 4)

    # The top vent occupies the full radiator footprint.
    active = chassis
    bounds("Top | glass side rail", -240.5, 240.5, -157.5, -144, 502, 506, steel, 0.8)
    bounds("Top | rear rim", -240.5, -224, -144, 157.5, 502, 506, steel, 0.8)
    bounds("Top | front rim", 215, 240.5, -144, 40.5, 502, 506, steel, 0.8)
    slab("Top | chamfered chamber roof",
         [(-224, 5), (215, 5), (215, 40.5), (240.5, 40.5),
          (143, 157.5), (-224, 157.5)], 502, 506, steel, 0.75)
    bounds("Top | front folded return", 235, 240.5, -155, 40.5, 486, 502, steel, 0.9)
    bounds("Top | upper rear crossmember", -238, -221, -147, 149, 484, 502, steel, 1.0)
    bounds("Top | radiator outer carrier", -220, 212, -144, -140, 491, 502, steel_edge, 0.7)
    bounds("Top | radiator inner carrier", -220, 212, -12, -5, 491, 502, steel_edge, 0.7)

    active = ventilation
    perforated("Top | ventilated steel lid", (-4.5, -69.5, 504.2),
               439, 149, 1.15, 3.85, 0.71, mesh_mat)
    for y in (-144.0, 5.0):
        box("Top | filter edge", (-4.5, y, 504.8), (439, 1.3, 1.4), steel_dark, 0.3)

    active = hidden
    bounds("Cable side | upper solid panel", -238, 143, 155.3, 157.5, 265, 502, steel, 0.8)
    bounds("Cable side | lower rail", -238, 143, 155.3, 157.5, 58, 74, steel, 0.65)
    bounds("Cable side | front section", -65, 143, 155.3, 157.5, 74, 265, steel, 0.65)
    bounds("Cable side | rear section", -238, -225, 155.3, 157.5, 74, 265, steel, 0.65)
    perforated("Cable side | PSU intake", (-145, 156.4, 169.5),
               160, 191, 1.25, 4.8, 0.73, mesh_mat, Y)

    bounds("PSU | black enclosure", -237.5, -87.5, 59, 145, 66, 216, steel_dark, 2.0)
    bounds("PSU | cable terminal panel", -87.5, -84, 63, 141, 70, 212, plastic3, 1.0)
    for z in (86, 108, 130, 152, 174, 196):
        for y in (81, 115):
            rounded("PSU | modular connector", (-82.5, y, z),
                    24, 13, 3, 1.8, plastic, X, 0.35, 3)
    box("PSU | mains recess", (-240.6, 95, 169), (0.4, 32, 22), rubber, 0.12)
    rounded("PSU | IEC shell", (-240.95, 95, 169), 28, 18, 0.65, 2.0, plastic2, NX, 0.12)
    rounded("PSU | IEC socket", (-241.31, 95, 169), 24, 14, 0.12, 1.4, rubber, NX)
    for y, z in ((89, 167), (101, 167), (95, 174)):
        box("PSU | mains pin", (-241.45, y, z), (0.25, 3.4, 1.0), nickel, 0.05)
    box("PSU | rocker switch", (-240.95, 127, 169), (1.3, 11, 17), plastic2, 0.4)

    for x in (-52, 83):
        box("Cable chamber | vertical cable guide", (x, 92, 288),
            (12, 10, 369), steel_dark, 1.0)
        for z in (145, 229, 313, 397):
            box("Cable chamber | strap", (x, 84.5, z), (25, 5, 14), rubber2, 0.8)

    # Angled intake. Local +Z points into the visible chamber.
    space(diagonal_center, diagonal)
    active = chassis
    for u in (-chamfer_length / 2 + 3, chamfer_length / 2 - 3):
        box("Chamfer | vertical folded edge", (u, 280, 3.1),
            (6, 444, 6.2), steel, 0.75)
    box("Chamfer | top header", (0, 496, 3.1),
        (chamfer_length - 12, 12, 6.2), steel, 0.7)
    box("Chamfer | bottom header", (0, 64, 3.1),
        (chamfer_length - 12, 12, 6.2), steel, 0.7)
    active = ventilation
    perforated("Chamfer | fine intake mesh", (0, 280, 1.1),
               chamfer_length - 12, 420, 1.05, 3.9, 0.76, mesh_mat)
    active = intake
    for u in (-71.5, 71.5):
        box("Intake | continuous frame rail", (u, 280, 20.4),
            (3, 420, 26.8), plastic, 0.7)
        box("Intake | side reveal", (u, 280, 34.0),
            (2.4, 416, 0.75), glossy, 0.25)
    space()

    # Each rotor is a closed twisted airfoil mesh.
    # The sweep and incidence change continuously from hub to tip.
    def rotor_mesh(radius, hub, count, thickness, luminous):
        nr = 14
        nc = 8
        verts = []
        faces = []
        smooth = []
        sector = tau / count
        for blade in range(count):
            offset = len(verts)
            for layer in (0, 1):
                for i in range(nr + 1):
                    t = i / nr
                    for j in range(nc + 1):
                        s = j / nc
                        edge = abs(2.0 * s - 1.0)
                        rr = hub - 1.2 + (radius - hub + 1.2) * t
                        rr -= (edge ** 4) * (t ** 8) * (2.5 if luminous else 2.0)
                        rr += (edge ** 3) * ((1.0 - t) ** 9) * 0.9
                        mid = (blade * sector + 0.12 +
                               (0.87 if luminous else 0.98) * (t ** 1.38) -
                               0.17 * sin(pi * t))
                        chord = sector * (0.78 + 0.175 * sin(pi * t) - 0.14 * t)
                        angle = mid + (s - 0.5) * chord
                        angle += 0.042 * sin(pi * s) * sin(pi * t)
                        twist = (s - 0.5) * thickness * (0.88 - 0.35 * t)
                        camber = thickness * 0.105 * sin(pi * s) * (0.65 + 0.35 * t)
                        height = twist + camber - thickness * 0.04
                        skin = (0.46 + 0.32 * sin(pi * s)) * (1.0 if luminous else 0.85)
                        height += skin if layer else -skin
                        verts.append((rr * cos(angle), rr * sin(angle), height))

            layer_size = (nr + 1) * (nc + 1)

            def idx(i, j, k):
                return offset + k * layer_size + i * (nc + 1) + j

            for i in range(nr):
                for j in range(nc):
                    for layer in (0, 1):
                        face = (idx(i, j, layer), idx(i + 1, j, layer),
                                idx(i + 1, j + 1, layer), idx(i, j + 1, layer))
                        faces.append(face if layer else tuple(reversed(face)))
                        smooth.append(len(faces) - 1)
            boundary = ([(i, 0) for i in range(nr)] +
                        [(nr, j) for j in range(nc)] +
                        [(i, nc) for i in range(nr, 0, -1)] +
                        [(0, j) for j in range(nc, 0, -1)])
            for j, a in enumerate(boundary):
                b = boundary[(j + 1) % len(boundary)]
                faces.append((idx(*a, 0), idx(*b, 0), idx(*b, 1), idx(*a, 1)))
                smooth.append(len(faces) - 1)
        return verts, faces, smooth

    def fan_frame(name, size, bore, depth, mat):
        n = 96
        half = size / 2
        corner = 4.2
        outside = []
        inside = []
        for i in range(n):
            a = tau * i / n
            c, s = cos(a), sin(a)
            ac, ass = abs(c), abs(s)
            distance = half / max(ac, ass)
            if min(ac, ass) * distance > half - corner:
                d = half - corner
                projection = d * (ac + ass)
                distance = projection + sqrt(max(0.0, projection * projection -
                                                   (2 * d * d - corner * corner)))
            outside.append((distance * c, distance * s))
            inside.append((bore * c, bore * s))
        annular(name, outside, inside, depth, mat, b=0.52,
                smooth_outer=False, smooth_inner=True,
                key=("fan_frame", size, bore, depth))

    def fan_strut(name, a, r0, r1, width, z, depth, sweep, mat):
        points = []
        for side in (-1, 1):
            seq = range(14) if side == -1 else range(13, -1, -1)
            for i in seq:
                t = i / 13
                rr = r0 + (r1 - r0) * t
                angle = a + sweep * (t ** 1.18)
                angle += side * width * (1.14 - 0.32 * t) / (2 * rr)
                points.append((rr * cos(angle), rr * sin(angle)))
        extrusion(name, points, depth, mat, (0, 0, z), Z, 0.32,
                  False, ("strut", round(a, 5), r0, r1, width, depth, sweep))

    def fan(name, p, r, size=120, luminous=False, rear=False, gpu=False):
        nonlocal origin, orientation
        old_o, old_r = origin.copy(), orientation.copy()
        origin = old_o + old_r @ V(p)
        orientation = old_r @ r

        if gpu:
            depth, bore, hub, blade_radius = 10.0, 51.8, 15.3, 50.8
            blade_count = 9
            rotor_depth = 8.4
        elif luminous:
            depth, bore, hub, blade_radius = 26.0, 66.3, 21.3, 64.8
            blade_count = 7
            rotor_depth = 20.5
        else:
            depth, bore, hub, blade_radius = 25.0, 56.0, 20.6, 55.0
            blade_count = 7
            rotor_depth = 20.0

        fan_frame(name + " | square shroud", size, bore, depth,
                  plastic if not gpu else alu)
        if luminous:
            ring(name + " | opal annulus", (0, 0, 8.9),
                 66.25, 64.95, 2.0, led_fans, Z, 0.15, 80)
            ring(name + " | upper bezel", (0, 0, 12.9),
                 68.2, 66.35, 0.9, glossy, Z, 0.15, 80)
        elif not gpu:
            ring(name + " | raised intake lip", (0, 0, 12.35),
                 58.0, 56.15, 1.2, plastic2, Z, 0.22, 72)
            ring(name + " | recessed intake lip", (0, 0, 11.85),
                 56.0, 55.45, 0.65, glossy, Z, 0.08, 72)

        key = ("rotor", size, luminous, gpu, blade_count)
        rotor_mat = led_fans if luminous else blade_black
        if (key, rotor_mat.name) in mesh_cache:
            instance(name + " | twisted rotor", mesh_cache[(key, rotor_mat.name)],
                     (0, 0, -0.9 if luminous else 0.0))
        else:
            verts, faces, smooth = rotor_mesh(blade_radius, hub, blade_count,
                                              rotor_depth, luminous)
            geometry(name + " | twisted rotor", verts, faces, rotor_mat,
                     (0, 0, -0.9 if luminous else 0.0), smooth=smooth, key=key)

        if luminous:
            for i in range(4):
                fan_strut(name + " | swept motor arm", i * pi / 2 + 0.24,
                          hub - 1.0, bore + 1.1, 6.1, 10.65, 3.1, 0.7, plastic)
            cylinder(name + " | motor", (0, 0, 0.0), hub, 22, plastic, Z, 0.7, 64)
            cylinder(name + " | centre cap", (0, 0, 11.6), hub + 0.7, 2.3,
                     plastic3, Z, 0.65, 64)
            ring(name + " | hub seam", (0, 0, 12.8), hub - 0.8, hub - 1.6,
                 0.42, glossy, Z, 0.08, 56)
        else:
            zarm = -3.95 if gpu else -10.6
            for i in range(4):
                fan_strut(name + " | motor support", i * pi / 2 + 0.32,
                          hub - 1.0, bore + 1.1, 3.8 if gpu else 4.0,
                          zarm, 1.8 if gpu else 2.8, 0.32, plastic)
            depth_hub = 9.6 if gpu else 23.2
            cylinder(name + " | rotor hub", (0, 0, 0), hub, depth_hub,
                     plastic2, Z, 0.8, 56)
            cylinder(name + " | cap", (0, 0, depth_hub / 2 + 0.25),
                     hub - 1.1, 0.75, plastic, Z, 0.25, 56)
            ring(name + " | hub trim", (0, 0, depth_hub / 2 + 0.67),
                 hub - 1.5, hub - 2.1, 0.18, glossy, Z, 0.0, 48)

        if not gpu:
            hole_pos = 62.25 if luminous else 52.5
            for sx in (-1, 1):
                for sy in (-1, 1):
                    x, y = sx * hole_pos, sy * hole_pos
                    angle = atan2(y, x) + pi / 2
                    if not luminous:
                        pad_points = [(-6.3, -5.2), (6.3, -5.2),
                                      (6.3, 2.5), (2.8, 6.2),
                                      (-2.8, 6.2), (-6.3, 2.5)]
                        extrusion(name + " | corner damper", pad_points,
                                  0.85, rubber2, (x, y, depth / 2 + 0.15),
                                  M.Rotation(angle, 3, "Z"), 0.25,
                                  key=("fan_pad",))
                    ring(name + " | fixing collar", (x, y, depth / 2 + 0.48),
                         3.15, 1.75, 0.6, screw_dark, Z, 0.1, 20)
                    screw(name + " | fixing", (x, y, depth / 2 + 0.8),
                          1.9, Z, screw_mat, False)
        origin, orientation = old_o, old_r

    active = intake
    space(diagonal_center, diagonal)
    for i, z in enumerate((140, 280, 420)):
        fan("Intake | fan " + str(i + 1), (0, z, 20.25), Z, 140, True)
    for z in (210, 350):
        box("Intake | frame joint", (0, z, 33.45), (137, 1.7, 0.8), plastic, 0.25)
    space()

    active = exhaust
    fan("Rear exhaust", (-225.9, -81, 350), X, 120, False, True)

    # Motherboard tray with unobstructed service and cable openings.
    active = tray
    bounds("Tray | rear flange", -238.5, -220, 42, 45, 84, 468, steel, 0.65)
    bounds("Tray | lower bridge", -220, 39, 42, 45, 84, 91, steel, 0.6)
    bounds("Tray | lower left upright", -220, -210, 42, 45, 91, 112, steel, 0.45)
    bounds("Tray | lower right upright", 5, 39, 42, 45, 91, 112, steel, 0.45)
    bounds("Tray | lower main sheet", -220, 39, 42, 45, 112, 137, steel, 0.5)
    bounds("Tray | centre main sheet", -220, 15, 42, 45, 137, 273, steel, 0.55)
    bounds("Tray | CPU opening left", -220, -204, 42, 45, 273, 393, steel, 0.5)
    bounds("Tray | CPU opening right", -60, 15, 42, 45, 273, 393, steel, 0.5)
    bounds("Tray | upper main sheet", -220, 15, 42, 45, 393, 428, steel, 0.55)
    bounds("Tray | cable divider", 15, 39, 42, 45, 242, 265, steel, 0.5)
    bounds("Tray | upper cable bridge", 15, 39, 42, 45, 399, 428, steel, 0.5)
    bounds("Tray | front flange", 38, 44, 42, 45, 137, 428, steel, 0.45)
    bounds("Tray | EPS left upright", -220, -203, 42, 45, 428, 451, steel, 0.4)
    bounds("Tray | EPS partition one", -153, -143, 42, 45, 428, 451, steel, 0.4)
    bounds("Tray | EPS partition two", -91, -81, 42, 45, 428, 451, steel, 0.4)
    bounds("Tray | top right upright", 0, 44, 42, 45, 428, 451, steel, 0.4)
    bounds("Tray | header", -220, 44, 42, 45, 451, 468, steel, 0.55)

    for z, h in ((189.5, 105), (332, 134)):
        rounded_ring("Tray | cable grommet", (26.5, 41.5, z),
                     25.5, h, 3.0, 3.8, 5, rubber, Y, 0.35)
    for z in (144, 155, 166, 177, 188, 199, 210, 221, 232,
              272, 283, 294, 305, 316, 327, 338, 349, 360, 371, 382, 393):
        box("Grommet | flexible lip", (18.7, 41.0, z), (5.8, 1.1, 9.7), rubber2, 0.2)
        box("Grommet | flexible lip", (34.3, 41.0, z), (5.8, 1.1, 9.7), rubber2, 0.2)

    bounds("Tray | raised lower pedestal", -220, 43, 28, 61, 58, 84, steel, 1.7)
    bounds("Tray | pedestal shadow line", -217, 40, 26.7, 28, 76, 80, steel_dark, 0.3)
    bounds("Tray | upper folded lip", -218, 41, 28, 42, 463, 468, steel_edge, 0.7)

    slab("Cable cover | angular front",
         [(44, 36), (51, 36), (84, 53), (84, 58),
          (50, 42), (44, 42)], 91, 430, steel_soft, 1.0)
    bounds("Cable cover | vertical return", 82, 87, 53, 85, 91, 430, steel, 0.9)
    slab("Cable cover | upper cap",
         [(44, 36), (51, 36), (87, 53), (87, 85), (44, 85)],
         430, 433, steel, 0.6)
    slab("Cable cover | lower cap",
         [(44, 36), (51, 36), (87, 53), (87, 85), (44, 85)],
         88, 91, steel, 0.6)

    cover_angle = math.atan2(17, 33)
    cover_axes = M.Rotation(cover_angle, 3, "Z") @ Y

    # ATX PCB, 244 x 305 mm.
    active = board
    rounded("Board | eight-layer PCB", (-109, 32.8, 272.5),
            244, 305, 1.6, 3.0, pcb, Y, 0.24, 5)

    mounting = [
        (-224, 127), (-70.5, 127), (6, 127),
        (-224, 278), (-70.5, 278), (6, 278),
        (-224, 418), (-70.5, 418), (6, 418)
    ]
    for x, z in mounting:
        cylinder("ATX | brass standoff", (x, 37.8, z), 3.6, 8.4, gold, Y, 0.2, 6)
        ring("ATX | plated mounting land", (x, 31.88, z),
             4.3, 2.0, 0.24, solder, Y, 0.0, 24)
        screw("ATX | mounting screw", (x, 31.72, z), 2.65, Y, screw_mat)

    for x in (-217, -212, -207, -202):
        box("PCB | audio isolation line", (x, 31.92, 185),
            (0.28, 0.12, 101), trace)

    for i in range(13):
        x = -187 + i * 4.8
        z = 210.5 + 0.25 * i
        box("PCB | differential route", (x, 31.92, z),
            (3.95, 0.12, 0.19), trace)
    for i in range(10):
        box("PCB | memory routing", (-64.5 + i * 0.62, 31.93, 377),
            (0.25, 0.12, 45), trace)

    active = components
    bounds("Rear IO | shield", -238.5, -236.8, -12, 34, 258, 419, alu_mid, 0.5)
    bounds("Rear IO | connector stack", -236.8, -208, -6.5, 32, 263, 414, steel_soft, 1.0)

    for i, z in enumerate((273, 291, 310, 331, 351, 372, 392, 407)):
        length = 11 if i in (0, 7) else 15
        rounded("Rear IO | port frame", (-238.75, 11, z),
                30, length, 0.65, 1.15, nickel, NX, 0.1, 3)
        rounded("Rear IO | port insert", (-239.15, 11, z),
                26.8, length - 2.4, 0.24, 0.8, plastic3, NX, 0.0, 3)
        if i in (1, 2, 4, 5):
            for y in (4.0, 18.0):
                box("Rear IO | USB insert", (-239.35, y, z),
                    (0.2, 10, 2.1), usb_blue, 0.05)

    io_profile = [(-230, 273), (-222, 264), (-194, 264),
                  (-184, 278), (-184, 388), (-173, 399),
                  (-173, 418), (-222, 418), (-230, 410)]
    slab("IO | sculpted IO armour", io_profile, -11.5, 17.5, alu, 1.8, "Y")
    slab("IO | IO top facet",
         [(-226, 408), (-211, 416), (-177, 416),
          (-177, 400), (-191, 385), (-226, 396)],
         -13.1, -11.5, alu_mid, 0.55, "Y")
    slab("IO | IO lower facet",
         [(-227, 277), (-218, 268), (-197, 268),
          (-188, 279), (-188, 325), (-227, 307)],
         -13.2, -11.5, alu_mid, 0.55, "Y")
    for i in range(5):
        z = 320 + i * 5.5
        slab("IO | diagonal IO inlay",
             [(-225, z), (-190, z + 16), (-190, z + 17.25), (-225, z + 1.25)],
             -12.1, -11.5, alu_light, 0.08, "Y")

    bounds("VRM | left heat spreader", -184, -162, 10.5, 31.9, 282, 391, alu, 1.2)
    for i in range(8):
        x = -182.4 + i * 2.6
        box("VRM | vertical fin", (x, 7.5, 336.5), (1.25, 6, 105),
            alu_mid if i in (0, 7) else alu, 0.25)
    bounds("VRM | upper heat spreader", -181, -77, 12.5, 31.9, 396, 416, alu, 1.3)
    for i in range(8):
        z = 398 + i * 2.25
        box("VRM | upper fin", (-129, 9.5, z),
            (100, 6, 1.05), alu_mid if i in (0, 7) else alu, 0.18)

    tube("VRM | heat pipe", bezier([
        (-172, 20, 286), (-172, 20, 329), (-172, 20, 375), (-172, 20, 388),
        (-172, 20, 403), (-163, 20, 406), (-150, 20, 406),
        (-126, 20, 406), (-103, 20, 406), (-80, 20, 406)
    ], 8), 3.1, alu_light, 12)

    for i in range(10):
        z = 290 + i * 10
        box("VRM | ferrite choke", (-155.5, 26.8, z), (9, 10.4, 8.6), plastic2, 0.5)
        box("VRM | driver", (-164, 30.5, z), (5.2, 3, 6.5), chip, 0.25)
    for i in range(8):
        x = -148 + i * 9.4
        box("VRM | upper choke", (x, 26.8, 390), (8.5, 10.4, 8), plastic2, 0.5)

    for i in range(11):
        z = 286 + i * 10.0
        cylinder("VRM | polymer capacitor", (-148.5, 27.1, z),
                 2.65, 9.8, alu_mid, Y, 0.3, 16)
        cylinder("VRM | capacitor top", (-148.5, 22, z),
                 2.4, 0.45, solder, Y, 0.05, 16)

    # LGA1200 mounting hardware remains visible around the pump.
    rounded("Socket | LGA1200 frame", (-113, 29.5, 332),
            78, 78, 5, 3.8, screw_mat, Y, 0.4)
    rounded("Socket | retention bracket", (-113, 26.2, 332),
            68, 68, 1.6, 3, nickel, Y, 0.2)
    rounded("CPU | integrated heat spreader", (-113, 24.7, 332),
            38, 38, 1.4, 1.2, nickel, Y, 0.15)
    for sx in (-1, 1):
        for sz in (-1, 1):
            x = -113 + sx * 37.5
            z = 332 + sz * 37.5
            cylinder("LGA1200 | mounting pillar", (x, 20.0, z),
                     3.45, 14, screw_mat, Y, 0.25, 24)
            screw("LGA1200 | mounting nut", (x, 13, z), 3.0, Y, nickel, False)

    # Four DIMM sockets, with A2 and B2 populated.
    dimm_x = (-56, -46, -36, -26)
    for i, x in enumerate(dimm_x):
        rounded("DIMM " + str(i + 1) + " | socket", (x, 25.85, 335),
                8.0, 140, 12.3, 1.0, plastic3, Y, 0.35, 3)
        box("DIMM | keyed opening", (x, 19.55, 335),
            (2.3, 0.35, 129), rubber, 0.08)
        for z in (267, 403):
            box("DIMM | locking ear", (x, 18.6, z),
                (7.2, 5.4, 7), plastic2, 0.65)
            box("DIMM | latch ridge", (x, 15.65, z),
                (6.0, 0.65, 2.5), alu_mid, 0.12)
        if i in (0, 2):
            for j in range(12):
                z = 276 + j * 10.7
                box("DIMM | contact group", (x, 19.27, z),
                    (1.1, 0.15, 7.8), gold, 0.02)

    def pcie_slot(name, x0, x1, z, reinforced=False):
        mid = (x0 + x1) / 2
        length = x1 - x0
        rounded(name + " | housing", (mid, 24.75, z),
                length, 9, 14.5, 1.2, plastic3, Y, 0.35, 3)
        if reinforced:
            for dz in (-4.15, 4.15):
                box(name + " | steel armour", (mid, 17.4, z + dz),
                    (length, 1.25, 1.05), alu_light, 0.18)
        box(name + " | socket gap", (mid, 17.28, z),
            (length - 4, 0.45, 2.05), rubber, 0.05)
        box(name + " | key", (x0 + 16.5, 16.9, z),
            (2.4, 1, 2.8), plastic2, 0.12)
        box(name + " | latch", (x1 + 3, 21.0, z),
            (8, 10.5, 10), plastic2, 0.8)
        if z != 224:
            for i in range(int((length - 8) / 4)):
                box(name + " | contact", (x0 + 4 + i * 4, 17.0, z),
                    (1.1, 0.25, 0.8), gold)

    pcie_slot("PCI_E1 | x16", -208, -118, 224, True)
    pcie_slot("PCI_E2 | x1", -208, -183, 199)
    pcie_slot("PCI_E3 | x16", -208, -118, 164, True)
    pcie_slot("PCI_E4 | x16", -208, -118, 131)

    def m2_shield(name, x0, x1, z, height, front_y):
        profile = [(x0, z - height / 2 + 3), (x0 + 3, z - height / 2),
                   (x1 - 7, z - height / 2), (x1, z - height / 2 + 6),
                   (x1, z + height / 2 - 3), (x1 - 3, z + height / 2),
                   (x0 + 7, z + height / 2), (x0, z + height / 2 - 5)]
        slab(name + " | armour", profile, front_y, 31.8, alu, 0.75, "Y")
        for i in range(4):
            zz = z - height * 0.28 + i * height * 0.17
            box(name + " | rib", ((x0 + x1) / 2, front_y - 0.48, zz),
                (x1 - x0 - 20, 0.95, 0.85), alu_mid, 0.12)
        for x in (x0 + 5.8, x1 - 5.8):
            screw(name + " | screw", (x, front_y, z), 1.8, Y, screw_mat, False)

    m2_shield("M2_1 | Shield Frozr", -203, -68, 255, 27, 17.5)
    m2_shield("M2_2 | Shield Frozr", -178, -65, 183, 18, 20.0)
    m2_shield("M2_3 | Shield Frozr", -199, -72, 147, 15, 19.5)

    chipset_profile = [(-59, 156), (-48, 143), (-4, 143), (5, 151),
                       (5, 196), (-7, 209), (-46, 209), (-59, 198)]
    slab("Board | chipset heatsink", chipset_profile, 19, 31.9, alu, 1.1, "Y")
    for i in range(9):
        z = 151 + i * 5.6
        slab("Board | chipset cooling rib",
             [(-48, z), (-8, z), (-4, z + 2.1), (-44, z + 2.1)],
             17.8, 19, alu_mid, 0.22, "Y")

    cylinder("CMOS | holder", (-87, 28, 204), 12, 7.8, plastic3, Y, 0.4, 40)
    cylinder("CMOS | CR2032", (-87, 23.7, 204), 10.1, 1.1, nickel, Y, 0.15, 40)
    ring("CMOS | stamped rim", (-87, 23.1, 204), 9.4, 8.75, 0.2, solder, Y, 0.0, 36)

    for i in range(6):
        z = 139 + i * 14
        cylinder("Audio | capacitor", (-216, 25.5, z),
                 3.45, 13, alu, Y, 0.32, 20)
        cylinder("Audio | capacitor top", (-216, 18.75, z),
                 3.05, 0.5, gold, Y, 0.08, 20)

    for z in (157, 176, 195):
        box("SATA | dual right angle connector", (8.4, 25.1, z),
            (9, 13.8, 15), plastic, 0.7)
        for dz in (-3.5, 3.5):
            box("SATA | port", (12.98, 25.0, z + dz),
                (0.25, 10, 4), rubber, 0.05)

    for x, z, w, h in (
        (-217, 239, 13, 13), (-211, 256, 9, 7), (-100, 135, 10, 8),
        (-91, 157, 10, 8), (-47, 231, 15, 12), (-24, 237, 9, 12),
        (-5, 258, 10, 10), (-11, 387, 8, 10), (-63, 406, 7, 8),
        (-74, 222, 10, 9), (-62, 211, 7, 7)
    ):
        rounded("PCB | controller IC", (x, 30.9, z), w, h, 2.2,
                0.7, chip, Y, 0.12, 3)
        for j in range(5):
            xx = x - w * 0.38 + j * w * 0.19
            for sz in (-1, 1):
                box("PCB | IC pin", (xx, 31.2, z + sz * (h / 2 + 0.5)),
                    (0.48, 0.65, 1.25), solder)

    smd_regions = [
        (-198, -77, 119.9, 125.0, 36),
        (-187, -115, 233, 239, 23),
        (-64, -16, 244, 262, 28),
        (-15, 1, 276, 298, 20),
        (-17, 1, 357, 394, 25),
        (-151, -80, 419, 424, 19),
        (-220, -204, 217, 230, 12),
        (-107, -73, 193, 197, 10)
    ]
    for x0, x1, z0, z1, count in smd_regions:
        cols = max(1, int((x1 - x0) / 3.8))
        rows = max(1, int((z1 - z0) / 2.35))
        indices = list(range(cols * rows))
        rng.shuffle(indices)
        for index in indices[:count]:
            x = x0 + (index % cols + 0.5) * (x1 - x0) / cols
            z = z0 + (index // cols + 0.5) * (z1 - z0) / rows
            box("PCB | SMD component", (x, 31.5, z),
                (2.0, 0.95, 1.05), ceramic if rng.random() < 0.4 else chip)
            for dx in (-1.09, 1.09):
                box("PCB | solder land", (x + dx, 31.58, z),
                    (0.42, 0.8, 1.12), solder)

    for x in (-182, -151, -120, -48, -22):
        box("PCB | internal header", (x, 28.8, 126), (18, 6.4, 5), plastic, 0.28)
        for j in range(8):
            box("PCB | header pin", (x - 7 + 2 * j, 24.45, 126),
                (0.55, 2.4, 0.65), gold)

    text_label("PCB | DDR4", "DDR4 BOOST",
               (-12.3, 31.78, 385), 2.8, ink_dark, Y, pi / 2, 0.025)
    text_label("PCB | PCI marking", "PCI_E1",
               (-103, 31.77, 223.5), 2.5, ink_dark, Y, 0.0, 0.025)

    # Main ATX connector and populated plug.
    rounded("ATX | 24-pin socket", (4.0, 24.5, 327),
            12.2, 52.2, 15, 1.3, plastic3, Y, 0.35, 3)
    rounded("ATX | 24-pin plug", (4.0, 11.6, 327),
            11.6, 50.7, 10.8, 1.1, plastic, Y, 0.3, 3)
    box("ATX | latch", (10.4, 14.0, 327), (2.2, 11, 12), plastic2, 0.5)
    for j in range(12):
        for x in (1.5, 6.5):
            rounded("ATX | crimp cavity", (x, 6.05, 303.9 + j * 4.2),
                    3.85, 3.75, 0.35, 0.6, rubber, Y, 0.0, 2)

    for x in (-192, -169):
        box("EPS | motherboard socket", (x, 25, 419.5),
            (19, 14, 10), plastic3, 0.5)
        box("EPS | CPU power plug", (x, 14, 419.5),
            (18, 8, 9.5), plastic, 0.45)

    # Memory. Exactly twelve separate windows on each DIMM.
    active = memory
    for slot, x in ((2, -46), (4, -26)):
        label = "Memory | DIMM " + str(slot)
        box(label + " | PCB", (x, -1.5, 335), (1.7, 43, 132.4), pcb, 0.3)
        for sx in (-1, 1):
            box(label + " | heat spreader", (x + sx * 2.35, -3.0, 335),
                (2.8, 42, 133), alu, 0.7)
            for j in range(20):
                z = 273.8 + j * 6.45
                box(label + " | cooling rib", (x + sx * 3.95, -4.6, z),
                    (0.6, 36, 2.8), alu_mid, 0.15)
        rounded(label + " | crown", (x, -25.0, 335),
                8.4, 134.5, 4.2, 1.65, alu_mid, Y, 0.45, 4)
        rounded(label + " | light carrier", (x, -27.25, 335),
                7.0, 130.5, 0.55, 1.3, plastic3, Y, 0.1, 4)
        for j in range(12):
            z = 278.35 + j * 10.3
            rounded(label + " | light window " + str(j + 1), (x, -27.89, z),
                    4.85, 7.55, 0.88, 0.85, led_ram, Y, 0.14, 3)
        for z in (270.3, 399.7):
            screw(label + " | crown screw", (x, -27.55, z), 1.15, Y, screw_mat, False)
        for sx in (-1, 1):
            box(label + " | polished shoulder", (x + sx * 3.86, -26.15, 335),
                (0.48, 0.85, 126), alu_light, 0.15)

    # 397 x 123 x 27 mm top radiator.
    active = cooler
    rounded("Radiator | body", (-12.5, -77.5, 489),
            397, 123, 26, 4.5, dark_fin, Z, 1.0)
    for y in (-137.5, -17.5):
        box("Radiator | sidewall", (-12.5, y, 488.5),
            (391, 3, 27), alu, 1.05)
        box("Radiator | folded lower edge", (-12.5, y, 475.9),
            (385, 3.5, 1.8), alu_mid, 0.38)
        box("Radiator | folded upper edge", (-12.5, y, 501.0),
            (385, 3.5, 1.8), alu_mid, 0.38)
    for x, width in ((-207, 8), (171.5, 29)):
        rounded("Radiator | end tank", (x, -77.5, 488.5),
                width, 119, 27, min(3.2, width / 2 - 0.1), alu, Z, 0.7)

    for i in range(18):
        y = -132.4 + i * 6.46
        box("Radiator | flat tube", (-23, y, 475.7),
            (359, 2.45, 1.4), aluminium, 0.12)
    for i in range(144):
        x = -201.8 + i * 2.48
        box("Radiator | cooling fin", (x, -77.5, 475.5),
            (0.32, 112, 1.0), dark_fin)

    for i, x in enumerate((-143, -23, 97)):
        fan("Silent Wings 4 | " + str(i + 1),
            (x, -77.5, 462.5), NZ, 120, False, False)

    for x in (-195.5, -90.5, -75.5, 29.5, 44.5, 149.5):
        for y in (-130, -25):
            screw("Radiator | mounting screw", (x, y, 501.8), 2.6, Z, screw_dark, False)

    for y in (-63, -96):
        cylinder("Radiator | port boss", (172, y, 472.5),
                 10.0, 5.0, alu, Z, 0.6, 40)
        cylinder("Radiator | compression fitting", (172, y, 466.2),
                 8.8, 7.6, plastic2, Z, 0.5, 40)
        for z in (463.6, 465.8, 468):
            ring("Radiator | fitting knurl", (172, y, z),
                 9.05, 8.35, 0.8, alu_mid, Z, 0.1, 36)
        cylinder("Radiator | hose ferrule", (172, y, 457.5),
                 7.6, 9.8, rubber2, Z, 0.4, 36)

    # Pump, with a solid horizontal bridge over the slatted face.
    active = pump
    px, pz = -113, 332

    rounded("Pump | copper cold plate", (px, 22, pz),
            56, 56, 4, 8, copper, Y, 0.45, 6)
    rounded("Pump | mounting base", (px, 16.5, pz),
            69, 73, 7, 7, alu, Y, 0.8, 6)

    mounting_profile = [(-43, -40), (-36, -44), (-28, -35), (28, -35),
                        (36, -44), (43, -40), (36, -27), (36, 27),
                        (43, 40), (36, 44), (28, 35), (-28, 35),
                        (-36, 44), (-43, 40), (-36, 27), (-36, -27)]
    extrusion("Pump | stainless mounting yoke", mounting_profile, 2.6,
              screw_mat, (px, 12.4, pz), Y, 0.55)

    rounded("Pump | motor housing", (px, -15.75, pz),
            74, 82, 53.5, 8.3, plastic, Y, 1.5, 7)
    rounded("Pump | front subframe", (px, -43.7, pz),
            74, 82, 3.0, 8.3, glossy, Y, 0.75, 7)
    rounded("Pump | dark optical backing", (px, -45.8, pz),
            69, 77, 1.25, 6, plastic3, Y, 0.25, 6)
    rounded_ring("Pump | outer polished bezel", (px, -48.6, pz),
                 74, 82, 2.35, 6.8, 8.5, glossy, Y, 0.55, 7)
    rounded_ring("Pump | inner shadow bezel", (px, -49.6, pz),
                 69.2, 77.2, 1.4, 4.6, 6.2, alu, Y, 0.3, 7)

    def optical_slat(name, x, width, sign, edge_distance):
        outer_end = 36.3 - max(0.0, 4.0 - edge_distance) * 0.8
        inner_end = 6.7 + max(0.0, 9.0 - edge_distance) * 0.44
        samples = 8
        verts = []
        faces = []
        for i in range(samples + 1):
            t = i / samples
            z = pz + sign * (inner_end + (outer_end - inner_end) * t)
            y = -51.45 + 3.2 * (t ** 5) + 0.24 * sin(pi * t)
            for dx, dy in ((-width / 2, 0), (width / 2, 0),
                           (width / 2, 3.1), (-width / 2, 3.1)):
                verts.append((x + dx, y + dy, z))
        for i in range(samples):
            for j in range(4):
                k = (j + 1) % 4
                a = 4 * i
                f = (a + j, a + k, a + 4 + k, a + 4 + j)
                faces.append(f if sign > 0 else tuple(reversed(f)))
        f0 = (3, 2, 1, 0)
        f1 = tuple(range(4 * samples, 4 * samples + 4))
        faces.extend((f0, f1) if sign > 0 else
                     (tuple(reversed(f0)), tuple(reversed(f1))))
        geometry(name, verts, faces, led_aio, bevel=0.24,
                 smooth=list(range(4 * samples)))

    for i in range(16):
        x = px - 30 + i * 4
        edge_distance = 33.0 - abs(x - px)
        for sign in (-1, 1):
            optical_slat("Pump | illuminated vertical diffuser",
                         x, 2.84, sign, edge_distance)

    for i in range(17):
        x = px - 32 + i * 4
        h = 70.7 - max(0, abs(x - px) - 27) * 0.85
        rounded("Pump | black separating louvre", (x, -49.0, pz),
                0.98, h, 5.25, 0.42, plastic, Y, 0.12, 3)

    band = [(-34.2, -10.7), (-28.0, -8.7), (-22.0, -7.2),
            (-16.0, -6.6), (16.0, -6.6), (22.0, -7.2),
            (28.0, -8.7), (34.2, -10.7), (34.2, 10.7),
            (28.0, 8.7), (22.0, 7.2), (16.0, 6.6),
            (-16.0, 6.6), (-22.0, 7.2), (-28.0, 8.7), (-34.2, 10.7)]
    extrusion("Pump | aluminium centre bridge", band, 2.3,
              alu_mid, (px, -52.55, pz), Y, 0.55, False, None, 3)

    for z in (320, 343):
        cylinder("Pump | swivel boss", (-75.0, -36.5, z),
                 9.4, 3.2, alu, X, 0.5, 40)
        cylinder("Pump | swivel union", (-70.5, -36.5, z),
                 8.9, 6.0, plastic2, X, 0.45, 40)
        cylinder("Pump | hose ferrule", (-64.8, -36.5, z),
                 7.7, 5.6, rubber2, X, 0.38, 36)
        for x in (-72.5, -70.7, -68.9):
            ring("Pump | compression ridge", (x, -36.5, z),
                 9.05, 8.5, 0.7, alu_mid, X, 0.1, 36)

    active = plumbing
    hose_paths = [
        [
            (-62, -36.5, 343),
            (-41, -38, 343), (-20, -58, 313), (9, -72, 290),
            (32, -83, 271), (65, -85, 270), (96, -79, 289),
            (139, -71, 315), (172, -63, 368), (172, -63, 419),
            (172, -63, 433), (172, -63, 444), (172, -63, 453)
        ],
        [
            (-62, -36.5, 320),
            (-42, -39, 320), (-19, -76, 286), (9, -95, 264),
            (35, -113, 244), (70, -114, 248), (103, -110, 269),
            (146, -105, 297), (172, -96, 357), (172, -96, 413),
            (172, -96, 429), (172, -96, 443), (172, -96, 453)
        ]
    ]
    for i, controls in enumerate(hose_paths):
        tube("Cooler | braided hose " + str(i + 1),
             bezier(controls, 18), 6.35, braid, 24, True)

    # Graphics card, 280 mm long, with a dual-slot vented bracket.
    active = graphics
    bounds("GPU | rear bracket spine", -238.5, -236.3, -97, 34, 192.96, 233.6, alu_light, 0.45)
    bounds("GPU | mounting return", -236.3, -228, 29, 34, 192.96, 233.6, alu, 0.4)
    for z in (202, 222):
        screw("GPU | case retention", (-228, 31.5, z), 2.05, X, screw_mat, False)

    for j, y in enumerate((-79, -54, -29, -4)):
        rounded("GPU | display connector frame", (-238.95, y, 218.5),
                18, 9.5, 1.0, 1.0, nickel, NX, 0.15, 3)
        rounded("GPU | display connector opening", (-239.55, y, 218.5),
                15.6, 7.1, 0.3, 0.8, rubber, NX, 0.0, 3)
        box("GPU | display connector tongue", (-239.8, y, 218.5),
            (0.3, 12.3, 1.7), plastic2, 0.05)
    for j in range(18):
        y = -91 + j * 6.6
        rounded("GPU | bracket exhaust slot", (-238.76, y, 202.5),
                3.2, 13.5, 0.6, 1.4, rubber, NX, 0.1, 3)

    rounded("GPU | main PCB", (-96.2, -46.5, 225.4),
            279.6, 124.8, 1.8, 2.9, pcb, Z, 0.3, 4)
    box("GPU | PCIe edge connector", (-163, 17.3, 224.7),
        (86, 4.2, 1.55), pcb2, 0.2)
    for i in range(40):
        if i == 7:
            continue
        box("GPU | edge contact", (-204 + i * 2.1, 17.7, 225.52),
            (1.2, 3.2, 0.12), gold)

    backplate = [(-235, -103), (-229, -109), (29, -109),
                 (44, -94), (44, 1), (29, 16), (-229, 16), (-235, 10)]
    slab("GPU | metal backplate", backplate, 227.2, 230, alu_mid, 0.9)
    slab("GPU | backplate diagonal facet",
         [(-232, -102), (-224, -106), (-156, -106), (-105, -55),
          (-120, -39), (-185, -88), (-232, -88)],
         230, 230.65, alu, 0.2)
    slab("GPU | backplate rear stripe",
         [(-223, 12), (-179, 12), (-146, -21), (-154, -31), (-198, 2), (-223, 2)],
         230, 230.65, alu_light, 0.2)
    slab("GPU | backplate nose facet",
         [(-24, -105), (27, -105), (40, -92), (40, 0), (27, 12),
          (-20, 12), (8, -18), (8, -70)],
         230, 230.65, alu, 0.22)

    for j in range(8):
        x = 14 + j * 2.95
        box("GPU | backplate exhaust detail", (x, -45, 230.84),
            (1.28, 53, 0.4), steel_dark, 0.15)
    for x, y in ((-224, -97), (-224, 5), (-191, -57), (-148, -86),
                 (-148, -8), (-82, -94), (-82, 2), (-34, -93),
                 (-34, 2), (31, -88), (31, -3)):
        screw("GPU | backplate screw", (x, y, 230.7), 2.15, Z, screw_dark, False)

    bounds("GPU | core heat spreader", -199, -104, -82, -11, 215, 224.5, nickel, 0.9)
    for x0, x1 in ((-228, -105), (-99, 36)):
        count = int((x1 - x0) / 1.75)
        for j in range(count):
            x = x0 + 0.48 + j * (x1 - x0 - 0.96) / max(1, count - 1)
            top = 215 if -199 < x < -104 else 223.5
            if -36 < x < 5:
                top = 211.5
            box("GPU | aluminium fin", (x, -45.5, (192.5 + top) / 2),
                (0.46, 113, top - 192.5), aluminium)

    for j in range(4):
        y = -84 + j * 22.0
        tube("GPU | nickel heat pipe", bezier([
            (-224, y, 214), (-199, y, 214), (-170, y, 212), (-141, y, 212),
            (-101, y, 212), (-43, y, 216), (13, y, 216),
            (29, y, 216), (36, y + 3, 211), (36, y + 6, 202)
        ], 7), 2.65, alu_light, 12)

    # Downward-facing fans and the surrounding angular shroud.
    for i, x in enumerate((-166, -33.5)):
        fan("Ventus | GPU fan " + str(i + 1), (x, -46.5, 185.8),
            NZ, 112, False, False, True)

    bounds("GPU | outer shroud rail", -235, 43, -109, -102.5, 180.5, 192.5, plastic, 1.2)
    bounds("GPU | inner shroud rail", -235, 43, 9.5, 16, 180.5, 192.5, plastic, 1.2)
    bounds("GPU | left shroud end", -235, -222, -102.5, 9.5, 180.5, 192.5, plastic2, 1.1)
    bounds("GPU | right shroud end", 22.5, 43, -102.5, 9.5, 180.5, 192.5, plastic2, 1.1)
    bounds("GPU | central shroud bridge", -110, -89.5, -102.5, 9.5,
           180.5, 192.5, plastic2, 1.15)

    for x in (-166, -33.5):
        for sx in (-1, 1):
            for sy in (-1, 1):
                pts = [(x + sx * 55.5, -46.5 + sy * 55.5),
                       (x + sx * 32, -46.5 + sy * 55.5),
                       (x + sx * 47.5, -46.5 + sy * 44),
                       (x + sx * 55.5, -46.5 + sy * 27)]
                slab("GPU | underside angular accent", pts, 179.85, 180.75,
                     alu_mid, 0.25)

    side_profile = [(-235, 184), (-228, 180), (-200, 180),
                    (-190, 188), (-131, 188), (-120, 181),
                    (-99, 181), (-90, 187), (-49, 187), (-42, 181),
                    (28, 181), (43, 192), (43, 216),
                    (33, 224), (5, 224), (5, 214), (25, 214),
                    (30, 207), (30, 196), (-47, 196), (-54, 192),
                    (-95, 192), (-104, 197), (-127, 197), (-138, 202),
                    (-211, 202), (-219, 210), (-219, 223), (-232, 223)]
    slab("GPU | sculpted side shroud", side_profile, -109.2, -103.5, plastic, 0.9, "Y")
    slab("GPU | side aluminium inlay",
         [(-226, 183), (-204, 183), (-193, 190),
          (-135, 190), (-126, 197), (-210, 197)],
         -110.05, -109.2, alu_mid, 0.25, "Y")
    slab("GPU | nose inlay", [(2, 183), (27, 183), (40, 193),
                              (40, 211), (34, 217), (34, 196), (24, 190), (8, 190)],
         -110.05, -109.2, alu_mid, 0.25, "Y")

    rounded("GPU | side badge carrier", (-162, -105.8, 211.7),
            101, 16, 5.4, 2.0, alu, Y, 0.55, 4)
    rounded("GPU | side badge", (-77, -105.8, 211.7),
            45, 15.5, 5.4, 2, alu, Y, 0.5, 4)

    for x in (-26.5, -7.0):
        box("GPU | 8-pin power socket", (x, -101.5, 218.2),
            (18.5, 15, 11.6), plastic3, 0.55)
        box("GPU | power plug", (x, -114.1, 218.2),
            (18.0, 10.2, 11.0), plastic, 0.55)
        box("GPU | locking tab", (x, -112.0, 224.5),
            (7, 12.5, 1.9), plastic2, 0.3)
        for dx in (-6.3, -2.1, 2.1, 6.3):
            for dz in (-2.3, 2.3):
                box("GPU | crimp housing", (x + dx, -119.4, 218.2 + dz),
                    (3.6, 0.6, 3.6), rubber2, 0.12)

    # A single combed GPU cable assembly, with two eight-pin terminations.
    active = wiring
    for i in range(8):
        x_start = (-26.5 if i < 4 else -7.0) + (-6.3 + (i % 4) * 4.2)
        x_end = -30.3 + i * 3.35
        for row in range(2):
            z0 = 215.9 + row * 4.6
            y_front = -134.6 - row * 3.35
            z_end = 98.0 + row * 3.6
            path = bezier([
                (x_start, -119.7, z0),
                (x_start, -130.5, z0), (x_start, y_front, 210), (x_start, y_front, 197),
                (x_start, y_front, 178), (x_end - 1, y_front, 154), (x_end, y_front + 1.5, 139),
                (x_end + 1, y_front + 3, 110), (x_end, -112, z_end), (x_end, -83, z_end),
                (x_end, -44, z_end), (x_end, 18, z_end), (x_end, 53, z_end),
                (x_end, 69, z_end), (-57, 76 + row * 4, 104), (-82, 81 + row * 4, 108)
            ], 8)
            tube("GPU | individual black sleeve", path, 1.45, cable_mat, 8, True)

    for z in (189, 154):
        rounded_ring("GPU | cable comb", (-16.8, -136.1, z),
                     39 if z == 189 else 33, 10.5, 1.25, 2.6,
                     2.1, plastic2, Z, 0.2, 3)

    for i in range(12):
        z = 303.9 + i * 4.2
        for row in range(2):
            x = 1.5 + row * 5.0
            yout = -8.5 - row * 3.7
            xpass = 24.1 + row * 3.7
            path = bezier([
                (x, 5.9, z), (x, -3, z), (x + 2.5, yout, z), (x + 8.5, yout, z),
                (x + 19, yout, z), (xpass, 3, z), (xpass, 17, z),
                (xpass, 29, z), (xpass, 40, z), (xpass, 52, z),
                (xpass, 65, z), (12, 75, z - 8), (-7, 79, z - 20)
            ], 6)
            tube("ATX | sleeved power conductor", path, 1.47, cable_mat, 8, True)

    for y in (9, 31):
        rounded_ring("ATX | cable comb", (26, y, 327),
                     10.8, 53.5, 1.1, 2.2, 2.3, plastic2, Y, 0.2, 3)

    for group, base_x in enumerate((-192, -169)):
        for i in range(4):
            for row in range(2):
                x = base_x - 6.2 + i * 4.12
                z = 417.1 + row * 4.45
                path = bezier([
                    (x, 10, z), (x, 4, z), (x, 2, 426), (x, 6, 431 + row * 3.7),
                    (x, 13, 439 + row * 3.7), (x, 30, 439 + row * 3.7),
                    (x, 49, 439 + row * 3.7),
                    (x, 65, 439 + row * 3.7), (x + 3, 81, 428), (x + 7, 84, 411)
                ], 6)
                tube("EPS | CPU power sleeve", path, 1.48, cable_mat, 8, True)

    tube("Pump | control cable", bezier([
        (-137, 4, 369), (-146, 6, 376), (-145, 0, 388), (-127, 0, 391),
        (-105, 0, 394), (-79, 1, 393), (-68, 12, 397),
        (-64, 16, 399), (-64, 24, 406), (-63, 29, 406)
    ], 9), 1.45, cable_mat, 10, True)

    for j, x in enumerate((-143, -23, 97)):
        tube("Radiator | hidden fan lead", bezier([
            (x + 51, -19, 466), (x + 55, -15.5, 465), (x + 57, -14.5, 474), (x + 50, -14.5, 481),
            (x + 33, -14.5, 487), (27, -14.5, 486), (15 + j * 2.4, -13, 481),
            (5 + j * 2.4, -10, 476), (8 + j * 2.4, 6, 460), (8 + j * 2.4, 31, 452)
        ], 7), 0.95, rubber2, 8)

    tube("Rear exhaust | lead", bezier([
        (-221, -24, 400), (-217, -18, 409), (-212, -18, 424), (-200, -15, 429),
        (-195, -12, 432), (-198, 7, 434), (-198, 21, 434),
        (-198, 31, 434), (-198, 42, 434), (-198, 58, 434)
    ], 7), 1.2, rubber2, 8)

    # The two single-surface glass panels meet without a structural corner post.
    active = glazing

    side_verts = [
        (-239.4, -157.5, 58.1), (240.5, -157.5, 58.1),
        (240.5, -157.5, 502.0), (-239.4, -157.5, 502.0)
    ]
    geometry("Tempered glass | panoramic side", side_verts,
             [(0, 1, 2, 3)], glass)

    front_verts = [
        (240.5, -157.5, 58.1), (240.5, 40.5, 58.1),
        (240.5, 40.5, 502.0), (240.5, -157.5, 502.0)
    ]
    geometry("Tempered glass | front", front_verts,
             [(0, 1, 2, 3)], glass)

    bounds("Glass | side upper seal", -239.4, 240.4, -157.4, -156.2,
           499.9, 502, rubber, 0.22)
    bounds("Glass | side lower seal", -239.4, 240.4, -157.4, -156.2,
           58.1, 60.0, rubber, 0.22)
    bounds("Glass | rear edge seal", -239.4, -237.2, -157.4, -156.2,
           60, 499.9, rubber, 0.2)
    bounds("Glass | front upper seal", 239.2, 240.4, -156.2, 40.4,
           499.9, 502, rubber, 0.22)
    bounds("Glass | front lower seal", 239.2, 240.4, -156.2, 40.4,
           58.1, 60, rubber, 0.22)
    bounds("Glass | diagonal edge seal", 239.2, 240.4, 38.3, 40.4,
           60, 499.9, rubber, 0.2)

    # A narrow silicone seam follows the exposed glass-to-glass joint.
    bounds("Glass | corner silicone seam", 239.92, 240.42, -157.42, -156.92,
           60, 499.9, rubber2, 0.12)

    active = chassis
    for z in (455, 481):
        cylinder("Rear | captive panel fastener", (-241.7, -148.4, z),
                 3.2, 2.4, screw_dark, X, 0.35, 24)

    # Preserve the physical axes and establish a useful collection origin.
    root["dimensions_mm"] = [481.0, 315.0, 506.0]
    root["millimetres_per_blender_unit"] = 100.0
    root["front_axis"] = "+X"
    root["glass_side_axis"] = "-Y"
    root["motherboard_plane_y_mm"] = 32.0
    root["radiator_mount"] = "Top"
    root["bottom_fans"] = 0


build()