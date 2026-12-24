/* Units the launcher converts, with the names people write in any of Booki's
   languages. Money is left out: rates need the network. */

// [symbol shown, factor to the base unit, names…]. The first is what an amount
// without a target converts to, unless `to` says otherwise.
export const KINDS = {
  length: [
    ["km", 1000, "km", "kilometro kilometros kilometre kilometres kilometer kilometers"],
    ["m", 1, "m", "metro metros metre metres meter meters"],
    ["cm", 0.01, "cm", "centimetro centimetros centimetre centimetres centimeter centimeters zentimeter"],
    ["mm", 0.001, "mm", "milimetro milimetros millimetre millimetres millimeter millimeters"],
    ["mi", 1609.344, "mi", "milla millas mile miles milha milhas meile meilen mille milles"],
    ["yd", 0.9144, "yd", "yarda yardas yard yards jarda jardas"],
    ["ft", 0.3048, "ft", "pie pies foot feet pe pes pied pieds fuss"],
    ["in", 0.0254, "in \"", "pulgada pulgadas inch inches polegada polegadas pouce pouces zoll"],
  ],
  mass: [
    ["kg", 1000, "kg", "kilo kilos kilogramo kilogramos kilogram kilograms kilogramme kilogrammes kilogramm"],
    ["g", 1, "g", "gramo gramos gram grams grama gramas gramme grammes gramm"],
    ["mg", 0.001, "mg", "miligramo miligramos milligram milligrams"],
    ["t", 1e6, "t", "tonelada toneladas tonne tonnes tonnen"],
    ["lb", 453.59237, "lb lbs", "libra libras pound pounds livre livres pfund"],
    ["oz", 28.349523125, "oz", "onza onzas ounce ounces onca oncas once onces unze unzen"],
  ],
  temperature: [
    ["°C", null, "c °c ºc", "celsius centigrados"],
    ["°F", null, "f °f ºf", "fahrenheit"],
    ["K", null, "k", "kelvin"],
  ],
  volume: [
    ["l", 1, "l", "litro litros litre litres liter liters"],
    ["ml", 0.001, "ml", "mililitro mililitros millilitre millilitres milliliter milliliters"],
    ["m³", 1000, "m3 m³", ""],
    ["gal", 3.785411784, "gal", "galon galones gallon gallons galao galoes gallone gallonen"],
    ["fl oz", 0.0295735295625, "floz", ""],
    ["cup", 0.2365882365, "", "taza tazas cup cups xicara xicaras tasse tasses tassen"],
  ],
  area: [
    ["m²", 1, "m2 m²", ""],
    ["km²", 1e6, "km2 km²", ""],
    ["ha", 1e4, "ha", "hectarea hectareas hectare hectares hektar"],
    ["ft²", 0.09290304, "ft2 ft²", ""],
    ["ac", 4046.8564224, "ac", "acre acres"],
  ],
  speed: [
    ["km/h", 1 / 3.6, "km/h kmh", ""],
    ["mph", 0.44704, "mph mi/h", ""],
    ["m/s", 1, "m/s", ""],
    ["kn", 0.514444444, "kn", "nudo nudos knot knots no nos noeud noeuds knoten"],
  ],
  // As Windows counts them: 1 GB is 1024 MB.
  data: [
    ["B", 1, "", "byte bytes octet octets"],
    ["KB", 1024, "kb", "kilobyte kilobytes"],
    ["MB", 1024 ** 2, "mb", "megabyte megabytes mega megas"],
    ["GB", 1024 ** 3, "gb", "gigabyte gigabytes giga gigas"],
    ["TB", 1024 ** 4, "tb", "terabyte terabytes tera teras"],
  ],
  time: [
    ["s", 1, "s seg sec", "segundo segundos second seconds seconde secondes sekunde sekunden"],
    ["min", 60, "min", "minuto minutos minute minutes minuten"],
    ["h", 3600, "h hr hrs", "hora horas hour hours heure heures stunde stunden"],
    ["d", 86400, "d", "dia dias day days jour jours tag tage tagen"],
    ["wk", 604800, "wk", "semana semanas week weeks semaine semaines woche wochen"],
  ],
};
// What a lone "10 km" most likely wants.
export const NATURAL = { km: "mi", mi: "km", m: "ft", ft: "m", cm: "in", in: "cm", yd: "m", mm: "in", kg: "lb", lb: "kg", g: "oz", oz: "g", "°C": "°F", "°F": "°C", K: "°C", l: "gal", gal: "l", "km/h": "mph", mph: "km/h", "m²": "ft²", "ft²": "m²", ha: "ac", ac: "ha" };

const plain = (text) => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const byName = new Map();
const bySymbol = new Map();
for (const [kind, rows] of Object.entries(KINDS)) for (const [symbol, factor, short, names] of rows) {
  const unit = { kind, symbol, factor };
  bySymbol.set(symbol, unit);
  for (const name of `${short} ${names}`.split(" ")) if (name) byName.set(plain(name), unit);
}

export const unitOf = (name) => byName.get(plain(name).replace(/\s+/g, "")) || null;
export const naturalTarget = (unit) => bySymbol.get(NATURAL[unit.symbol]) || null;

const toKelvin = { "°C": (v) => v + 273.15, "°F": (v) => (v + 459.67) / 1.8, K: (v) => v };
const fromKelvin = { "°C": (v) => v - 273.15, "°F": (v) => v * 1.8 - 459.67, K: (v) => v };
export function convert(value, from, to) {
  if (from.kind !== to.kind) return null;
  if (from.kind === "temperature") {
    const kelvin = toKelvin[from.symbol](value);
    return kelvin < 0 ? null : fromKelvin[to.symbol](kelvin);
  }
  return (value * from.factor) / to.factor;
}
