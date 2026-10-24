import json, sys
from PIL import Image, ImageDraw
S = sys.argv[1]; ts = json.load(open(f"{S}/jev/sample_t.json"))
W, H, C = 360, 203, 4
for k in range(0, len(ts), 12):
    part = ts[k:k+12]; rows = (len(part)+C-1)//C
    sheet = Image.new("RGB", (W*C, H*rows), "white"); d = ImageDraw.Draw(sheet)
    for i, t in enumerate(part):
        im = Image.open(f"{S}/f2/{int(t/2)+1:05d}.jpg").resize((W, H))
        x, y = (i % C)*W, (i//C)*H; sheet.paste(im, (x, y))
        d.rectangle([x, y, x+70, y+18], fill="yellow"); d.text((x+3, y+3), f"{k+i}:{int(t)}", fill="black")
    sheet.save(f"{S}/jev/sheet{k//12}.jpg", quality=40)
