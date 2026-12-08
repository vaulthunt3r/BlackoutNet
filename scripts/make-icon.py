"""Render the UI's original integer-grid antenna at native Windows icon sizes."""
from PIL import Image, ImageDraw
from pathlib import Path
import json

root = Path(__file__).resolve().parent.parent
brand = json.loads((root / 'ui/assets/brand.json').read_text())
out = root / 'icons'
out.mkdir(exist_ok=True)

def render(size, tray=False):
    scale = max(1, size // (16 if tray or size <= 32 else 20))
    offset = (size - brand['grid'] * scale) // 2
    im = Image.new('RGBA', (size, size), brand['background'])
    draw = ImageDraw.Draw(im)
    for x, y, w, h in brand['rectangles']:
        draw.rectangle((offset+x*scale, offset+y*scale,
                        offset+(x+w)*scale-1, offset+(y+h)*scale-1), fill=brand['foreground'])
    return im

sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
frames = [render(size) for size in sizes]
frames[-1].save(out / 'icon.png')
frames[-1].save(out / 'icon.ico', sizes=[(s, s) for s in sizes], append_images=frames[:-1])
render(32, tray=True).save(out / 'tray.png')
path = ''.join(f'M{x} {y}h{w}v{h}h{-w}z' for x, y, w, h in brand['rectangles'])
(out / 'icon.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" shape-rendering="crispEdges"><path fill="{brand["background"]}" d="M0 0h20v20H0z"/><path fill="{brand["foreground"]}" transform="translate(2 2)" d="{path}"/></svg>\n')

# A contact sheet makes the small, native sizes reviewable without opening apps.
preview = Image.new('RGB', (640, 200), '#22252a')
draw = ImageDraw.Draw(preview)
for i, size in enumerate(sizes[:7]):
    x = 16 + i * 88
    preview.paste(render(size), (x, 32))
    draw.text((x, 104), f'{size}px', fill='white')
    preview.paste(render(16).resize((48, 48), Image.Resampling.NEAREST), (x, 133))
preview.save(out / 'preview.png')

ico = Image.open(out / 'icon.ico')
assert ico.ico.sizes() == {(s, s) for s in sizes}
for size in sizes:
    image = ico.ico.getimage((size, size)).convert('RGBA')
    assert image.tobytes() == render(size).tobytes(), f'ICO frame {size} was resampled'
    assert len(image.getcolors()) == 2, f'Antialiasing found in {size}px icon'
print(f'Generated {len(sizes)} sharp icon sizes, tray PNG and SVG from ui/assets/brand.json')
