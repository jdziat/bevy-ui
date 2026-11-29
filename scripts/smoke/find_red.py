# Prints "x y" of the first red traffic light in a screenshot (the window's top-left marker), or "none".
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
w, h = im.size
for y in range(0, min(200, h)):
    for x in range(0, min(800, w)):
        r, g, b = im.getpixel((x, y))
        if r > 200 and g < 125 and b < 140 and r - g > 80 and g - b < 40:
            print(x, y); raise SystemExit(0)
print("none")
