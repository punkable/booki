/* global document, Image */
/* Rebuild NSIS and WiX artwork with Booki's 2D vector mark.
   Run node scripts/gen-installer-bmps.mjs after installing Playwright Chromium. */
import { readFileSync, writeFileSync } from "node:fs";
import { launchBrowser } from "../tests/harness.mjs";

const vector = name => "data:image/svg+xml;base64," + readFileSync(new URL(`../assets/brand/svg/${name}.svg`, import.meta.url)).toString("base64");

// Both installers use uncompressed 24-bit BGR rows aligned to four bytes.
function bitmap(w, h, rgba) {
  const stride = (w * 3 + 3) & ~3;
  const file = Buffer.alloc(54 + stride * h);
  file.write("BM");
  for (const [offset, value] of [[2, file.length], [10, 54], [14, 40], [18, w], [22, h], [34, stride * h]]) file.writeUInt32LE(value, offset);
  file.writeUInt16LE(1, 26);
  file.writeUInt16LE(24, 28);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const pixel = (y * w + x) * 4;
      const dest = 54 + (h - 1 - y) * stride + x * 3;
      for (let c = 0; c < 3; c++) file[dest + c] = rgba[pixel + 2 - c];
    }
  }
  return file;
}

const browser = await launchBrowser();
try {
  const page = await browser.newPage();
  for (const [name, w, h] of [["sidebar", 164, 314], ["header", 150, 57], ["wix-dialog", 493, 312], ["wix-banner", 493, 58]]) {
    const rgba = await page.evaluate(async ({ w, h, mark, logo }) => {
      const canvas = document.createElement("canvas");
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "white";
      ctx.fillRect(0, 0, w, h);
      async function draw(src, x, y, width, height) {
        const image = new Image();
        image.width = width * 3;
        image.height = height * 3;
        image.src = src;
        await image.decode();
        ctx.drawImage(image, x, y, width, height);
      }
      if (h < 60) {
        // Leave the localized WiX heading and description unobstructed.
        if (w > 150) await draw(mark, w - 48, 10, 38, 36);
        else await draw(logo, 18, 13, 112, 31);
      } else {
        // The rest of the WiX dialog is reserved for native text.
        const width = w > 164 ? 156 : w;
        const gradient = ctx.createLinearGradient(0, 0, width, h);
        gradient.addColorStop(0, "#fff2df");
        gradient.addColorStop(.57, "#f7e9d9");
        gradient.addColorStop(1, "#c6dfda");
        ctx.fillStyle = gradient;
        ctx.fillRect(0, 0, width, h);
        await draw(logo, width / 2 - 58, 54, 116, 32);
        const bar = (x, y, width, height, radius, color) => {
          ctx.fillStyle = color;
          ctx.beginPath();
          ctx.roundRect(x, y, width, height, radius);
          ctx.fill();
        };
        bar(width / 2 - 14, 0, 28, 6, [0, 0, 4, 4], "#36323a");
        bar(width / 2 - 61, h - 70, 122, 36, 8, "#ffffffde");
        ["#397b80", "#dfaa75", "#35333c", "#c97752"].forEach((color, i) => bar(width / 2 - 52 + i * 28, h - 63, 20, 20, 4, color));
        bar(width / 2 + 12, h - 40, 8, 2, 1, "#35333c");
      }
      return Array.from(ctx.getImageData(0, 0, w, h).data);
    }, { w, h, mark: vector("isotype"), logo: vector("logo") });
    writeFileSync(new URL(`../src-tauri/installer/${name}.bmp`, import.meta.url), bitmap(w, h, rgba));
  }
} finally {
  await browser.close();
}
