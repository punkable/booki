/* The launcher's sums and conversions. */
import test from "node:test";
import assert from "node:assert/strict";
import { answer, calculate, readNumber } from "../src/dock/calc.js";

const says = (query, lang = "en") => answer(query, lang)?.text ?? null;

test("sums follow the usual order", () => {
  for (const [text, value] of [["2+3*4", 14], ["(2+3)*4", 20], ["2^3^2", 512], ["-2^2", -4], ["10 / 4", 2.5], ["2(3+4)", 14], ["3 x 4", 12], ["sqrt 16 + 1", 5], ["2 pi", 2 * Math.PI], ["0.1+0.2", 0.1 + 0.2]]) assert.equal(calculate(text), value, text);
  for (const bad of ["2+", "(2", "2 3", "2**3", "alert(1)", "2)", "", "1/0", "constructor"]) assert.equal(calculate(bad), null, bad);
});

test("percentages mean what people mean", () => {
  assert.equal(says("15% de 80", "es"), "12");
  assert.equal(says("15% of 80"), "12");
  assert.equal(says("80 + 15%"), "92");
  assert.equal(says("80 - 15%"), "68");
  assert.equal(says("200 * 10%"), "20");
});

test("numbers are read and written the way the language does", () => {
  assert.equal(readNumber("1.234,5"), 1234.5);
  assert.equal(readNumber("1,234.5"), 1234.5);
  assert.equal(readNumber("1.500", "."), 1500);
  assert.equal(readNumber("1.500", ","), 1.5);
  assert.equal(says("1.500 * 2", "es"), says("1500*2", "es"));
  assert.equal(says("1,5 * 2", "es"), "3");
  assert.deepEqual(answer("12345,5 * 2", "de"), { text: "24.691", copy: "24691", from: "12345,5 * 2" });
  assert.equal(answer("10/4", "es").copy, "2,5");
  assert.equal(says("0.1+0.2"), "0.3");
});

test("units convert in any of the languages, and alone to their usual pair", () => {
  assert.equal(says("10 km a millas", "es"), "6,21371 mi");
  assert.equal(says("10 miles in km"), "16.0934 km");
  assert.equal(says("72 f to c"), "22.2222 °C");
  assert.equal(says("5 gb en mb", "es"), "5120 MB");
  assert.equal(says("3 h en min", "es"), "180 min");
  assert.deepEqual(answer("2 kg"), { text: "4.40925 lb", copy: "4.40924524", from: "2 kg" });
  assert.equal(says("100 km/h to mph"), "62.1371 mph");
  assert.equal(says("6 Fuss nach cm", "de"), "182,88 cm");
  assert.equal(says("20 °c en °f", "es"), "68 °F");
  assert.equal(says("10 km to kg"), null);
  assert.equal(says("-300 c to f"), null, "colder than there is");
});

test("things to look for are left alone", () => {
  for (const text of ["7", "7-zip", "2024", "1.234", "office 365", "22-12-2026", "2026/12/22", "555-1234", "photoshop", "3d", "windows 11", "5 apps"]) assert.equal(says(text), null, text);
});
