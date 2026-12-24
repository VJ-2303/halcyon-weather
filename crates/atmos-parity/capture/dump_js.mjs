// Regenerates `crates/atmos-parity/fixtures/` from a local checkout of `atmos-weather-app` v1.14.0.
// Pass `ATMOS_REF=/path/to/atmos-weather-app` (defaults to `../../../reference/atmos-weather-app`).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const refRoot = process.env.ATMOS_REF
  ? path.resolve(process.env.ATMOS_REF)
  : path.resolve(__dirname, '../../../reference/atmos-weather-app');
const importRef = rel => import(pathToFileURL(path.join(refRoot, rel)).href);

const {
  CW, K, LAND, SH, X0,
  conditionLabel, createDay, createScene, fromWeatherCode, hourLabel, lightAt, paletteAt, screen, widen,
} = await importRef('src/print/scene.js');
const { pack } = await importRef('src/print/print.js');
const { GRID, ICON_NAMES, colourOf, iconGrid, inkIcon, pixelIconSize } = await importRef('src/ui/pixel-icons.js');

const outDir = path.join(__dirname, '..', 'fixtures');
fs.mkdirSync(outDir, { recursive: true });

// Exact mirror of painter.js logic without OffscreenCanvas DOM dependency.
function paintFrame(scene, day, size, frame) {
  const { cells, up, rows } = size;
  widen(cells, up);
  const P = paletteAt(day, frame.h);
  scene.render(day, P, {
    h: frame.h,
    t: frame.t,
    rainT: frame.rainT,
    flash: frame.flash,
    bolt: frame.bolt,
  });
  const light = lightAt(day.solar(frame.h));
  const lx = X0 + light.x * K;
  const ly = light.y * K + up;
  const low = Math.min(1, (LAND * 1.4) / rows) * 1.1;
  const reach = P.wave * 1.4;
  const narrow = (138 * K) / CW;
  const whole = P.wave <= 0 ? P.a : P.wave >= 1 ? P.b : null;
  const a = P.a.map(v => pack(v));
  const b = P.b.map(v => pack(v));
  const plain = whole === P.a ? a : b;
  a[0] = b[0] = pack(P.mix[0]);
  const front = new Uint8Array(CW * rows);
  if (!whole) {
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < CW; x++) {
        const dx = (x - lx) * narrow;
        const dy = (y - ly) * low;
        front[y * CW + x] = reach - Math.sqrt(dx * dx + dy * dy) / (170 * K) > screen(x >> 1, y >> 1) * 0.4 ? 1 : 0;
      }
    }
  }
  const rgba = new Uint32Array(CW * rows);
  const drawn = scene.idx.length;
  for (let i = 0; i < rgba.length; i++) {
    const k = i < drawn ? scene.idx[i] : 0;
    rgba[i] = (whole ? plain : front[i] ? b : a)[frame.invert ? 3 - k : k];
  }
  const sky = P.tone[0] < 0.5 ? 0 : 1;
  const tint = frame.invert
    ? [3, 2, 1, 0, sky].map(k => P.mix[k]).with(4, P.mix[3 - sky])
    : [0, 1, 2, 3, sky].map(k => P.mix[k]);
  return {
    idx: Buffer.from(scene.idx.subarray(0, CW * SH)),
    rgba: Buffer.from(rgba.buffer, rgba.byteOffset, rgba.byteLength),
    tint,
    wave: P.wave,
    lx,
    ly,
  };
}

function makeHourly(spec) {
  if (spec === 'clear') return Array.from({ length: 25 }, (_, i) => ({ temp: 10 + 4 * Math.sin(i / 4), condition: 'clear' }));
  if (spec === 'partly-cloudy') return Array.from({ length: 25 }, () => ({ temp: 14, condition: 'partly-cloudy' }));
  if (spec === 'cloudy') return Array.from({ length: 25 }, () => ({ temp: 11, condition: 'cloudy' }));
  if (spec === 'rain-light') return Array.from({ length: 25 }, () => ({ temp: 9, condition: 'rain', intensity: 0.35 }));
  if (spec === 'rain-heavy') return Array.from({ length: 25 }, () => ({ temp: 8, condition: 'rain', intensity: 1.0 }));
  if (spec === 'storm') return Array.from({ length: 25 }, () => ({ temp: 18, condition: 'storm', intensity: 1.0 }));
  if (spec === 'snow') return Array.from({ length: 25 }, () => ({ temp: -2, condition: 'snow', intensity: 0.75 }));
  if (spec === 'wind') return Array.from({ length: 25 }, () => ({ temp: 13, condition: 'wind', intensity: 1.0 }));
  if (spec === 'fog') return Array.from({ length: 25 }, () => ({ temp: 7, condition: 'fog', intensity: 1.0 }));
  if (spec === 'mixed-gaps') {
    // Tests: null/NaN temp carry-forward, 1-hour shower gap bridging, rain->snow transition, storm pink suppression
    return Array.from({ length: 25 }, (_, i) => {
      const temp = i === 0 ? null : i === 5 ? NaN : 5 + i * 0.2;
      if (i === 5) return { temp, condition: 'storm', intensity: 0.9 };
      if (i === 9 || i === 11) return { temp, condition: 'rain', intensity: 0.7 };
      if (i === 12 || i === 13) return { temp, condition: 'snow', intensity: 0.8 };
      if (i === 18) return { temp, condition: 'fog', intensity: 0.9 };
      if (i === 20) return { temp, condition: 'storm', intensity: 0.8 };
      return { temp, condition: 'clear' };
    });
  }
  throw new Error(`Unknown spec: ${spec}`);
}

const cases = [];

function addCase(name, { cells, up, rows, spec, sunrise = 6.5, sunset = 19.5, from = 0, snowed = 0, h, t = 0, rainT = 0, flash = 0, bolt = false, invert = false }) {
  widen(cells, up);
  const hourly = makeHourly(spec);
  const day = createDay(hourly, { sunrise, sunset, from, snowed });
  const scene = createScene();
  const res = paintFrame(scene, day, { cells, up, rows }, { h, t, rainT, flash, bolt, invert });
  const id = cases.length;
  const idxFile = `case_${String(id).padStart(3, '0')}.idx`;
  const rgbaFile = `case_${String(id).padStart(3, '0')}.rgba`;
  fs.writeFileSync(path.join(outDir, idxFile), res.idx);
  fs.writeFileSync(path.join(outDir, rgbaFile), res.rgba);
  cases.push({
    name,
    cells,
    up,
    rows,
    spec,
    sunrise,
    sunset,
    from,
    snowed,
    h,
    t,
    rainT,
    flash,
    bolt,
    invert,
    idxFile,
    rgbaFile,
    tint: res.tint,
    hourLabel24: hourLabel(h, 24),
    hourLabel12: hourLabel(h, 12),
    conditionLabel24: conditionLabel(day, h, 24),
    conditionLabel12: conditionLabel(day, h, 12),
    tempAtH: day.temp(Math.min(day.bars - 1, Math.max(0, h))),
  });
}

// 1. All 4 reference sizes at noon & night
for (const [cells, up] of [[276, 0], [276, 200], [500, 0], [900, 40]]) {
  const rows = LAND + up + 50;
  addCase(`size_${cells}x${up}_noon`, { cells, up, rows, spec: 'clear', sunrise: 8.4, sunset: 15.9, h: 12.0 });
  addCase(`size_${cells}x${up}_night`, { cells, up, rows, spec: 'clear', sunrise: 8.4, sunset: 15.9, h: 23.0 });
}

// 2. Key solar hours across clear day (exercises every palette stop + wave front)
for (const h of [0.0, 4.2, 5.6, 6.2, 7.0, 7.6, 8.2, 9.6, 12.0, 15.2, 17.7, 18.3, 19.0, 20.3, 21.5, 23.5]) {
  addCase(`clear_hour_${h}`, { cells: 276, up: 0, rows: 266, spec: 'clear', h, t: 0.25 });
}

// 3. All weather conditions + snowed + animation frames
addCase('partly_cloudy_day', { cells: 276, up: 0, rows: 266, spec: 'partly-cloudy', h: 13.0, t: 0.5 });
addCase('cloudy_day', { cells: 276, up: 0, rows: 266, spec: 'cloudy', h: 11.0, t: 0.08333333333333333 });
addCase('rain_light', { cells: 276, up: 0, rows: 266, spec: 'rain-light', h: 14.0, t: 0.5, rainT: 0.041666666666666664 });
addCase('rain_heavy', { cells: 276, up: 0, rows: 266, spec: 'rain-heavy', h: 14.0, t: 0.5, rainT: 0.25 });
addCase('storm_calm', { cells: 276, up: 0, rows: 266, spec: 'storm', h: 16.0, t: 0.5, rainT: 0.25 });
addCase('storm_flash_bolt_invert', { cells: 276, up: 24, rows: 290, spec: 'storm', h: 16.0, t: 0.5, rainT: 0.25, flash: 0.9, bolt: true, invert: true });
addCase('storm_flash_decay', { cells: 276, up: 0, rows: 266, spec: 'storm', h: 16.0, t: 0.5, rainT: 0.25, flash: 0.45, bolt: true, invert: false });
addCase('snow_fresh', { cells: 276, up: 0, rows: 266, spec: 'snow', h: 10.0, t: 0.5 });
addCase('snow_settled_morning', { cells: 276, up: 0, rows: 266, spec: 'snow', h: 3.0, snowed: 1, t: 0.5 });
addCase('wind_day', { cells: 276, up: 0, rows: 266, spec: 'wind', h: 15.0, t: 0.5 });
addCase('fog_morning', { cells: 276, up: 0, rows: 266, spec: 'fog', h: 9.0, t: 0.5 });
addCase('fog_noon', { cells: 276, up: 0, rows: 266, spec: 'fog', h: 12.5, t: 0.5 });

// 4. Birds early & late, chimney smoke, midnight continuity `from`
addCase('birds_early', { cells: 340, up: 20, rows: 286, spec: 'clear', sunrise: 6.0, sunset: 20.033333333333335, h: 7.2, t: 0.3333333333333333 });
addCase('birds_late', { cells: 340, up: 20, rows: 286, spec: 'clear', sunrise: 6.0, sunset: 20.033333333333335, h: 18.6, t: 0.6666666666666666 });
addCase('from_offset_storm', { cells: 400, up: 30, rows: 296, spec: 'storm', from: 48, h: 10.5, t: 0.25, rainT: 0.125 });

// 5. Polar June sunset wrap + mixed weather gaps
addCase('polar_sunset_wrap', { cells: 276, up: 0, rows: 266, spec: 'clear', sunrise: 3.0, sunset: 0.5, h: 22.0, t: 0.5 });
addCase('mixed_gaps_noon', { cells: 276, up: 0, rows: 266, spec: 'mixed-gaps', h: 11.5, t: 0.5, rainT: 0.041666666666666664 });
addCase('mixed_gaps_snow', { cells: 276, up: 0, rows: 266, spec: 'mixed-gaps', h: 13.0, t: 0.5 });
addCase('mixed_gaps_dusk', { cells: 276, up: 0, rows: 266, spec: 'mixed-gaps', h: 19.5, t: 0.5 });

// 6. Export WMO code mappings + icon data for unit parity tests
const wmo = {};
for (const code of [0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82, 85, 86, 95, 96, 99, 999]) {
  wmo[code] = fromWeatherCode(code);
}
const icons = {};
for (const name of ICON_NAMES) {
  const grid = iconGrid(name);
  const inkBuckets = {};
  const dayColors = {};
  const nightColors = {};
  const svg = inkIcon(name);
  for (const row of grid) {
    for (const ch of row) {
      if (ch === '.') continue;
      dayColors[ch] = colourOf(ch, { night: false });
      nightColors[ch] = colourOf(ch, { night: true });
    }
  }
  icons[name] = { dayColors, nightColors, inkSvgHasInk3: svg.includes('--ink-3-px') };
}
const iconSizes = {};
for (const dpr of [1, 1.25, 1.5, 2, 2.5, 3]) {
  iconSizes[String(dpr)] = pixelIconSize(dpr);
}

fs.writeFileSync(path.join(outDir, 'manifest.json'), JSON.stringify({ cases, wmo, icons, iconSizes, grid: GRID }, null, 2));
console.log(`Dumped ${cases.length} scene/painter parity cases to ${outDir}`);
