# Prints "x y" of the first red traffic light in a screenshot (the window's top-left marker), or "none".
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
w, h = im.size
for y in range(0, min(200, h)):
    for x in range(0, min(800, w)):
        r, g, b = im.getpixel((x, y))
        if r > 170 and g < 130 and b < 130 and r - g > 50:
            print(x, y); raise SystemExit(0)
print("none")
