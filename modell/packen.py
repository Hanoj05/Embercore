"""Packt die Bilder aus rendern.py in eine Datei: python3 packen.py ORDNER pc.dat
Aufbau: Anzahl der Blickwinkel, dann je Blickwinkel Rechner (JPEG), Deckkraft (PNG, grau), Leuchten (JPEG), jeweils Länge + Inhalt."""
import glob, io, struct, sys
from PIL import Image, ImageChops, ImageFilter

folder, target = sys.argv[1:]
bases = sorted(glob.glob(f"{folder}/grund_*.png"))
size = Image.open(bases[0]).width
# Zum Rand hin ausblenden, sonst sähe man an Schatten und Lichtschein die Kante des Bilds
ramp = [min(1.0, min(x, size - 1 - x) / (size * 0.13)) for x in range(size)]
ramp = [int(255 * v * v * (3 - 2 * v)) for v in ramp]
row = Image.new("L", (size, 1)); row.putdata(ramp)
fade = ImageChops.multiply(row.resize((size, size)), row.resize((size, size)).transpose(Image.Transpose.ROTATE_90))
data = struct.pack("<I", len(bases))
for path in bases:
    base, light = Image.open(path).convert("RGBA"), Image.open(path.replace("grund_", "licht_")).convert("RGB")
    alpha = ImageChops.multiply(base.getchannel("A"), fade)
    # Weicher Schein um die Leuchten, wie ihn eine Kamera sieht
    haze = light.filter(ImageFilter.GaussianBlur(size * 0.03)).point(lambda v: int(v * 0.5))
    light = ImageChops.multiply(ImageChops.screen(light, haze), Image.merge("RGB", [fade] * 3))
    rgb = Image.merge("RGB", [ImageChops.multiply(base.getchannel(c), alpha) for c in "RGB"])
    for image, kind, options in ((rgb, "JPEG", {"quality": 90}), (alpha.quantize(32, dither=0).convert("L"), "PNG", {"optimize": True}),
                                 (light, "JPEG", {"quality": 88, "subsampling": 0})):
        buffer = io.BytesIO()
        image.save(buffer, kind, **options)
        data += struct.pack("<I", buffer.tell()) + buffer.getvalue()
open(target, "wb").write(data)
print(len(bases), "Blickwinkel,", round(len(data) / 1e6, 1), "MB")
