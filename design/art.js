// Made-up artwork for the mock: nothing here is a real film's. Each title has five colours
// and a motif, and its poster and backdrop are drawn from those as an SVG picture. The
// marks, the icons and the faces of users are here too.

const hex = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const mix = (a, b, t) =>
  "#" + hex(a).map((v, i) => Math.round(v + (hex(b)[i] - v) * t).toString(16).padStart(2, "0")).join("");
const hash = (text) => [...text].reduce((h, c) => (Math.imul(h, 31) + c.charCodeAt(0)) >>> 0, 7);
const rng = (seed) => () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;

const MOTIFS = {
  sun(w, h, p, r) {
    const R = Math.min(w, h) * 0.27;
    let s = `<circle cx="${w * (0.5 + r() * 0.25)}" cy="${h * 0.44}" r="${R}" fill="${p[2]}"/>`;
    for (let i = 0; i < 4; i++) {
      const y = h * (0.56 + i * 0.11), amp = h * 0.04 * (1 + i * 0.4);
      let d = `M0 ${h}L0 ${y}`;
      for (let k = 1; k <= 6; k++) {
        d += ` Q${(w * (k - 0.5)) / 6} ${y + (r() - 0.5) * amp * 3} ${(w * k) / 6} ${y + (r() - 0.5) * amp * 2}`;
      }
      s += `<path d="${d}L${w} ${h}Z" fill="${mix(p[3], p[4], i / 3)}"/>`;
    }
    return s;
  },
  peaks(w, h, p, r) {
    let s = `<circle cx="${w * 0.74}" cy="${h * 0.22}" r="${Math.min(w, h) * 0.075}" fill="${p[2]}"/>`;
    for (let i = 0; i < 4; i++) {
      const base = h * (0.46 + i * 0.14), n = 7 + i * 2;
      let d = `M0 ${h}`;
      for (let k = 0; k <= n; k++) {
        d += ` L${(w * k) / n} ${base - (k % 2 ? 1 : 0) * h * (0.24 - i * 0.045) * (0.55 + r() * 0.6)}`;
      }
      s += `<path d="${d}L${w} ${h}Z" fill="${mix(p[3], p[4], i / 3)}"/>`;
    }
    return s;
  },
  grid(w, h, p) {
    const hz = h * 0.58, R = Math.min(w, h) * 0.3;
    let s = `<circle cx="${w / 2}" cy="${hz}" r="${R}" fill="${p[2]}"/>`;
    for (let i = 0; i < 5; i++) {
      s += `<rect y="${hz - (i + 0.7) * R * 0.17}" width="${w}" height="${R * (0.02 + i * 0.012)}" fill="${p[1]}"/>`;
    }
    s += `<rect y="${hz}" width="${w}" height="${h - hz}" fill="${p[4]}"/>`;
    for (let i = 0; i < 10; i++) {
      const y = hz + (h - hz) * Math.pow(i / 10, 2.2);
      s += `<path d="M0 ${y}H${w}" stroke="${p[3]}" stroke-width="${(w / 800) * (1 + i * 0.4)}" opacity=".85"/>`;
    }
    for (let i = -12; i <= 12; i++) {
      s += `<path d="M${w / 2 + i * w * 0.02} ${hz}L${w / 2 + i * w * 0.17} ${h}" stroke="${p[3]}" stroke-width="${w / 500}" opacity=".85"/>`;
    }
    return s;
  },
  orbit(w, h, p, r) {
    let s = "";
    for (let i = 0; i < 80; i++) {
      s += `<circle cx="${r() * w}" cy="${r() * h}" r="${(w / 900) * (r() * 1.6 + 0.5)}" fill="#fff" opacity="${0.25 + r() * 0.6}"/>`;
    }
    const R = Math.min(w, h) * 0.44, cx = w * 0.72, cy = h * 0.62;
    s += `<radialGradient id="pl" cx=".32" cy=".28" r=".95"><stop offset="0" stop-color="${p[2]}"/><stop offset="1" stop-color="${p[4]}"/></radialGradient>`;
    s += `<circle cx="${cx}" cy="${cy}" r="${R}" fill="url(#pl)"/>`;
    s += `<ellipse cx="${cx}" cy="${cy}" rx="${R * 1.75}" ry="${R * 0.36}" fill="none" stroke="${p[3]}" stroke-width="${R * 0.045}" transform="rotate(-18 ${cx} ${cy})"/>`;
    s += `<circle cx="${w * 0.2}" cy="${h * 0.27}" r="${R * 0.11}" fill="${p[3]}"/>`;
    return s;
  },
  city(w, h, p, r) {
    const u = w / 100;
    let s = `<circle cx="${w * 0.3}" cy="${h * 0.3}" r="${Math.min(w, h) * 0.12}" fill="${p[2]}"/>`;
    for (let layer = 0; layer < 2; layer++) {
      let x = 0;
      while (x < w) {
        const bw = u * (4 + r() * 6), bh = h * (0.2 + r() * 0.4) * (layer ? 1 : 0.7), y = h - bh;
        s += `<rect x="${x}" y="${y}" width="${bw}" height="${bh}" fill="${layer ? p[4] : p[3]}"/>`;
        if (layer) {
          for (let yy = y + u; yy < h - u; yy += u * 1.7) {
            for (let xx = x + u * 0.6; xx < x + bw - u; xx += u * 1.3) {
              if (r() > 0.62) s += `<rect x="${xx}" y="${yy}" width="${u * 0.6}" height="${u * 0.9}" fill="${p[2]}"/>`;
            }
          }
        }
        x += bw + u * 0.2;
      }
    }
    return s;
  },
  waves(w, h, p, r) {
    let s = `<circle cx="${w * 0.68}" cy="${h * 0.3}" r="${Math.min(w, h) * 0.16}" fill="${p[2]}"/>`;
    for (let i = 0; i < 6; i++) {
      const y = h * (0.46 + i * 0.1), a = h * 0.022 * (1 + i * 0.3), ph = r() * 6;
      let d = `M0 ${h}L0 ${y}`;
      for (let x = 0; x <= w; x += w / 48) d += ` L${x} ${y + Math.sin((x / w) * Math.PI * (3 + i) + ph) * a}`;
      s += `<path d="${d}L${w} ${h}Z" fill="${mix(p[3], p[4], i / 5)}"/>`;
    }
    return s;
  },
  beams(w, h, p, r) {
    let s = "";
    for (let i = 0; i < 4; i++) {
      const x = w * (0.16 + i * 0.22 + r() * 0.05);
      s += `<path d="M${x} 0H${x + w * 0.1}L${x - w * 0.12} ${h}H${x - w * 0.3}Z" fill="${p[2]}" opacity="${0.1 + i * 0.05}"/>`;
    }
    const dx = w * 0.62, dw = w * 0.11;
    s += `<rect x="${dx}" y="${h * 0.36}" width="${dw}" height="${h * 0.64}" fill="${p[2]}"/>`;
    s += `<circle cx="${dx + dw / 2}" cy="${h * 0.56}" r="${dw * 0.15}" fill="${p[4]}"/>`;
    s += `<path d="M${dx + dw * 0.2} ${h}L${dx + dw * 0.3} ${h * 0.63}Q${dx + dw / 2} ${h * 0.59} ${dx + dw * 0.7} ${h * 0.63}L${dx + dw * 0.8} ${h}Z" fill="${p[4]}"/>`;
    s += `<path d="M${dx} ${h}H${dx - w * 0.28}L${dx} ${h * 0.84}Z" fill="${p[2]}" opacity=".3"/>`;
    return s;
  },
  arcs(w, h, p, r) {
    const cx = r() > 0.5 ? 0 : w, R = Math.hypot(w, h);
    let s = "";
    for (let i = 9; i > 0; i--) s += `<circle cx="${cx}" cy="${h}" r="${(R * i) / 10}" fill="${[p[2], p[3], p[4], p[1]][i % 4]}"/>`;
    return s;
  },
  road(w, h, p) {
    const hz = h * 0.52, vx = w / 2;
    let s = `<circle cx="${vx}" cy="${hz}" r="${Math.min(w, h) * 0.21}" fill="${p[2]}"/>`;
    s += `<rect y="${hz}" width="${w}" height="${h - hz}" fill="${p[3]}"/>`;
    s += `<path d="M0 ${hz}V${hz - h * 0.08}H${w * 0.12}L${w * 0.16} ${hz}ZM${w * 0.79} ${hz}L${w * 0.83} ${hz - h * 0.12}H${w}V${hz}Z" fill="${p[4]}"/>`;
    s += `<path d="M${vx - w * 0.004} ${hz}H${vx + w * 0.004}L${w * 0.8} ${h}H${w * 0.2}Z" fill="${p[4]}"/>`;
    for (let i = 0; i < 7; i++) {
      const t0 = Math.pow(i / 7, 2), t1 = Math.pow((i + 0.5) / 7, 2);
      const y0 = hz + (h - hz) * t0, y1 = hz + (h - hz) * t1, w0 = w * (0.002 + t0 * 0.012), w1 = w * (0.002 + t1 * 0.012);
      s += `<path d="M${vx - w0} ${y0}H${vx + w0}L${vx + w1} ${y1}H${vx - w1}Z" fill="${p[2]}"/>`;
    }
    return s;
  },
  panes(w, h, p, r) {
    let s = "";
    for (let i = 0; i < 9; i++) {
      s += `<rect x="${r() * w * 0.9}" y="${r() * h * 0.8}" width="${w * (0.12 + r() * 0.25)}" height="${h * (0.2 + r() * 0.5)}" fill="${[p[2], p[3], p[4]][i % 3]}" opacity="${0.22 + r() * 0.35}"/>`;
    }
    for (let i = 0; i < 7; i++) {
      const x = w * (0.08 + r() * 0.84), y = h * (0.55 + r() * 0.45);
      s += `<ellipse cx="${x}" cy="${y}" rx="${w * 0.028}" ry="${h * 0.17}" fill="${p[4]}" transform="rotate(${-40 + r() * 80} ${x} ${y + h * 0.17})"/>`;
    }
    return s;
  },
  bars(w, h, p, r) {
    let s = "", y = 0;
    while (y < h) {
      const bh = h * (0.012 + r() * 0.05);
      let x = 0;
      while (x < w) {
        const bw = w * (0.02 + r() * 0.2);
        if (r() > 0.45) s += `<rect x="${x}" y="${y}" width="${bw}" height="${bh * 0.8}" fill="${[p[2], p[3], p[4]][Math.floor(r() * 3)]}" opacity="${0.35 + r() * 0.6}"/>`;
        x += bw;
      }
      y += bh;
    }
    const R = Math.min(w, h) * 0.21;
    s += `<circle cx="${w / 2}" cy="${h / 2}" r="${R}" fill="${p[0]}" stroke="${p[2]}" stroke-width="${w * 0.006}"/>`;
    return s;
  },
  field(w, h, p) {
    const hz = h * 0.6, tx = w * 0.72, t = w * 0.004;
    let s = `<circle cx="${w * 0.34}" cy="${hz - h * 0.06}" r="${Math.min(w, h) * 0.25}" fill="${p[2]}"/>`;
    s += `<rect y="${hz}" width="${w}" height="${h - hz}" fill="${p[4]}"/>`;
    for (let i = -14; i <= 14; i++) s += `<path d="M${w / 2 + i * w * 0.01} ${hz}L${w / 2 + i * w * 0.12} ${h}" stroke="${p[3]}" stroke-width="${t}"/>`;
    s += `<path d="M${tx} ${hz}V${h * 0.16}M${tx - w * 0.03} ${hz}L${tx} ${h * 0.2}L${tx + w * 0.03} ${hz}M${tx - w * 0.02} ${h * 0.4}H${tx + w * 0.02}M${tx - w * 0.012} ${h * 0.28}H${tx + w * 0.012}" stroke="${p[3]}" stroke-width="${t}" fill="none"/>`;
    s += `<circle cx="${tx}" cy="${h * 0.16}" r="${w * 0.007}" fill="${p[2]}"/>`;
    return s;
  },
};

const drawn = new Map();

/** The picture of `item`, `w` by `h`, as an address an `<img>` takes. */
function art(item, w, h) {
  const key = `${item.id}:${w}x${h}`;
  if (!drawn.has(key)) {
    const p = item.p, r = rng(hash(item.id) + w);
    const svg =
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">` +
      `<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${p[0]}"/><stop offset="1" stop-color="${p[1]}"/></linearGradient>` +
      `<radialGradient id="v" cx=".5" cy=".45" r=".8"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".5"/></radialGradient>` +
      `<filter id="g" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".85" numOctaves="2" seed="4"/><feColorMatrix values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .16 0"/></filter></defs>` +
      `<rect width="${w}" height="${h}" fill="url(#s)"/>` +
      MOTIFS[item.motif](w, h, p, r) +
      `<rect width="${w}" height="${h}" fill="url(#v)"/><rect width="${w}" height="${h}" filter="url(#g)"/></svg>`;
    drawn.set(key, "data:image/svg+xml;utf8," + encodeURIComponent(svg));
  }
  return drawn.get(key);
}
/** What an item's artwork lends the ground behind it: its colour, kept dark. */
function tintOf(item) {
  const [r, g, b] = hex(mix(item.p[0], item.p[1], 0.5)).map((v) => v / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  const hue = !d ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  const strength = d ? d / (1 - Math.abs(max + min - 1)) : 0;
  return `hsl(${Math.round(hue * 60)} ${Math.round(Math.min(strength, 0.5) * 100)}% 11%)`;
}
const poster = (item) => art(item, 600, 900);
const backdrop = (item) => art(item, 1600, 900);
/** A frame out of it, as an episode's picture or a place along the seek bar is. */
const still = (item, n) => art({ ...item, id: `${item.id}/${n}` }, 800, 450);

// The marks: blocks, as the name has it. Blit's points on, Blitfin's is a fin.
const MARK = ["#d6ff62", "#c6ff3a", "#b3ec2a", "#9ed61f", "#88c014"];
const SHAPES = { blit: [[0, 5], [0.5, 4], [1, 3], [1.5, 2], [2, 1]], blitfin: [[4, 1], [3, 2], [2, 3], [0, 5], [1, 4]] };
/** A program's mark, `size` high in rem. */
function mark(which, size = 1.5) {
  const blocks = SHAPES[which]
    .map(([top, count], x) =>
      Array.from({ length: count }, (_, i) => `<rect x="${x * 118}" y="${(top + i) * 118}" width="104" height="104" rx="18" fill="${MARK[x]}"/>`).join(""))
    .join("");
  return `<svg class="mark" viewBox="0 0 576 576" style="width:${size}rem;height:${size}rem" aria-hidden="true">${blocks}</svg>`;
}
/** The mark on its tile, as a program's icon is. */
function icon(which, size = 4) {
  return `<span class="app-icon" style="width:${size}rem;height:${size}rem;border-radius:${size * 0.225}rem">${mark(which, size * 0.56)}</span>`;
}

/** A user's face where the server has no picture of them: blocks again, from their name. */
function face(name, size = 2) {
  const r = rng(hash(name)), hue = hash(name) % 360;
  let cells = "";
  for (let y = 0; y < 5; y++) {
    for (let x = 0; x < 3; x++) {
      if (r() > 0.45) {
        for (const column of new Set([x, 4 - x])) cells += `<rect x="${column * 10 + 7}" y="${y * 10 + 7}" width="9" height="9" rx="1.5"/>`;
      }
    }
  }
  return `<svg class="face" viewBox="0 0 64 64" style="width:${size}rem;height:${size}rem;background:hsl(${hue} 55% 30%);fill:hsl(${hue} 90% 82%)" aria-hidden="true">${cells}</svg>`;
}

// The signs on buttons and rows: lines two wide on a square of twenty-four, as the programs'
// own are (`crates/app/icons`).
const line = (d) => `<path d="${d}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`;
const full = (d) => `<path d="${d}" fill="currentColor"/>`;
const SIGNS = {
  play: full("M7 4.5 19.5 12 7 19.5z"),
  pause: full("M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"),
  search: line("M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5 20 20"),
  info: line("M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5.5M12 7.6v.1"),
  heart: line("M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.600-7 10-7 10z"),
  check: line("M5 12.5 9.500 17 19 7.500"),
  plus: line("M12 5v14M5 12h14"),
  close: line("M6 6l12 12M18 6 6 18"),
  back: line("M15 5l-7 7 7 7"),
  forth: line("M9 5l7 7-7 7"),
  down: line("M6 9l6 6 6-6"),
  up: line("M12 19V6m-6 6 6-6 6 6"),
  star: full("M12 3.500l2.600 5.400 5.900.800-4.300 4.100 1.050 5.900L12 16.900l-5.250 2.800 1.050-5.900-4.300-4.100 5.900-.800z"),
  filter: line("M4 6h16M7 12h10M10 18h4"),
  sort: line("M7 5v14m0 0-3-3m3 3 3-3M17 19V5m0 0-3 3m3-3 3 3"),
  folder: line("M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"),
  film: line("M4 5h16v14H4zM8 5v14M16 5v14M4 9.500h4M4 14.500h4M16 9.500h4M16 14.500h4"),
  volume: line("M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM15.500 9a4 4 0 0 1 0 6M18 6.500a7.500 7.500 0 0 1 0 11"),
  fullscreen: line("M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"),
  turn: line("M5 8h5a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2zM13.500 4a6.500 6.500 0 0 1 6.500 6.500M17.200 9.200 20 12l2.800-2.800"),
  subtitles: line("M3 6h18v12H3zM6.500 14.500h5M14 14.500h3.500M6.500 11h2.500M11.500 11h6"),
  audio: line("M4 10v4M8 6v12M12 9v6M16 4v16M20 10v4"),
  speed: line("M4.500 17a8.500 8.500 0 1 1 15 0M12 13l4-4.500"),
  options: line("M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4"),
  next: full("M6 5l10 7-10 7zM17 5h2v14h-2z"),
  previous: full("M18 5 8 12l10 7zM5 5h2v14H5z"),
  rewind: line("M11 6.500 6 12l5 5.500M18 6.500 13 12l5 5.500"),
  forward: line("M13 6.500 18 12l-5 5.500M6 6.500 11 12l-5 5.500"),
  again: line("M20 12a8 8 0 1 1-2.300-5.700M20 4v4.500h-4.500"),
  user: line("M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.500 20a7.500 7.500 0 0 1 15 0"),
  users: line("M9 11.500a3.500 3.500 0 1 0 0-7 3.500 3.500 0 0 0 0 7zM2.500 19.500a6.500 6.500 0 0 1 13 0M16 4.700a3.500 3.500 0 0 1 0 6.600M18.500 14.300a6.500 6.500 0 0 1 3 5.200"),
  leave: line("M15 17l5-5-5-5M20 12H9M12 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h6"),
  keys: line("M3 7h18v10H3zM7 10.500h.1M11 10.500h.1M15 10.500h.1M8 13.500h8"),
  size: line("M4 18 8.500 7 13 18M5.600 14.500h5.800M15 18l2.800-7 2.800 7M16 15.800h3.600"),
  server: line("M4 5h16v6H4zM4 13h16v6H4zM7.500 8h.1M7.500 16h.1"),
  code: line("M7 8.500h.1M12 8.500h.1M17 8.500h.1M7 12h.1M12 12h.1M17 12h.1M7 15.500h.1M12 15.500h.1M17 15.500h.1"),
  eye: line("M2.500 12s3.500-6.500 9.500-6.500S21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 14.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5z"),
  skip: line("M5 6l7 6-7 6zM13 6l7 6-7 6z"),
  home: line("M4 11 12 4l8 7v8a1 1 0 0 1-1 1h-4.500v-6h-5v6H5a1 1 0 0 1-1-1z"),
  clock: line("M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7.500V12l3 2"),
  erase: line("M9 6h11v12H9l-5-6zM12.500 9.500l4.500 5M17 9.500l-4.500 5"),
};
/** A sign, `size` across in rem. */
const sign = (name, size = 1.25) =>
  `<svg class="sign" viewBox="0 0 24 24" style="width:${size}rem;height:${size}rem" aria-hidden="true">${SIGNS[name]}</svg>`;
