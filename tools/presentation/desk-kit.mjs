/* Shared pieces for the realistic captures (desktop.mjs, clips.mjs): photo
   wallpapers from Unsplash (Unsplash License, cached in the ignored
   public/stills/) and brand app icons from Simple Icons (CC0 data; the marks
   remain their owners' trademarks). */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import * as si from 'simple-icons';

const here = dirname(fileURLToPath(import.meta.url));
const cache = resolve(here, 'public/stills'); mkdirSync(cache, { recursive: true });

export const WALLS = {
  valley: '1506744038136-46273834b3fb', // misty valley at dawn
  peaks: '1477346611705-65d1883cee1e', // red peaks at dusk
  lake: '1501785888041-af3ef285b470', // mountain lake
};
export async function wallpaper(key) {
  const file = resolve(cache, `wall-${key}.jpg`);
  if (!existsSync(file)) {
    const res = await fetch(`https://images.unsplash.com/photo-${WALLS[key]}?w=2560&q=82&fm=jpg`);
    if (!res.ok) throw new Error(`wallpaper ${key}: HTTP ${res.status}`);
    writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  }
  return `data:image/jpeg;base64,${readFileSync(file).toString('base64')}`;
}

/** Photos for a sample folder, small. Unsplash too. */
const PHOTOS = ['1469474968028-56623f02e42e', '1441974231531-c6227db76b6e', '1470071459604-3b5ec3a7fe05', '1519681393784-d120267933ba', '1464822759023-fed622ff2c3b', '1447752875215-b2761acb3c5d', '1433086966358-54859d0ed716', '1472214103451-9374bd1c798e', '1501785888041-af3ef285b470', '1477346611705-65d1883cee1e', '1506744038136-46273834b3fb', '1500530855697-b586d89ba3ee'];
export async function photos() {
  return Promise.all(PHOTOS.map(async (id) => {
    const file = resolve(cache, `photo-${id}.jpg`);
    if (!existsSync(file)) {
      const res = await fetch(`https://images.unsplash.com/photo-${id}?w=360&h=270&fit=crop&q=75&fm=jpg`);
      if (!res.ok) throw new Error(`photo ${id}: HTTP ${res.status}`);
      writeFileSync(file, Buffer.from(await res.arrayBuffer()));
    }
    return `data:image/jpeg;base64,${readFileSync(file).toString('base64')}`;
  }));
}

/** Sample folders for the real folder view: Downloads by date, a trip's photos.
 *  Dates are relative to `now` (seconds). */
export async function folders(now) {
  const pictures = await photos();
  const day = 86400;
  const downloads = [['Invoice 2026-114.pdf', 300, 182000], ['Design review.fig', 5400, 4300000], ['Screenshot 2026-10-21.png', 9000, 812000], ['Contracts', day * 1.1, 0], ['booki-demo.mp4', day * 1.3, 48200000], ['Quarterly report.docx', day * 3, 1240000], ['Budget 2027.xlsx', day * 4, 356000], ['Fonts.zip', day * 12, 9800000], ['Meeting notes.txt', day * 19, 4200], ['Logo pack.zip', day * 60, 15300000]]
    .map(([name, age, size]) => ({ name, path: `C:/Users/me/Downloads/${name}`, is_dir: !name.includes('.'), modified: Math.round(now - age), ...(size ? { size } : {}) }));
  const trip = pictures.map((_, i) => ({ name: `IMG_${2041 + i}.jpg`, path: `C:/Users/me/Pictures/Trip/${i}.jpg`, is_dir: false, modified: Math.round(now - i * 900), size: 3200000 + i * 91000 }));
  return `(() => { const pictures = ${JSON.stringify(pictures)}, lists = { Downloads: ${JSON.stringify(downloads)}, Trip: ${JSON.stringify(trip)} };
    const of = (path) => (/Trip$/.test(path) ? 'Trip' : 'Downloads');
    const old = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (cmd, args = {}) => {
      if (cmd === 'folder_summary') return Promise.resolve(of(args.path) === 'Trip' ? { folders: 0, files: 12, pictures: 12 } : { folders: 1, files: 9, pictures: 2 });
      if (cmd === 'list_dir') return Promise.resolve(lists[of(args.path)].filter((f) => f.name.toLowerCase().includes((args.query || '').toLowerCase())).slice(args.offset || 0, (args.offset || 0) + (args.limit || 80)));
      if (cmd === 'file_thumbnail') { const m = /Trip\\/(\\d+)\\.jpg$/.exec(args.path); return Promise.resolve(m ? pictures[+m[1]] : /\\.(png|mp4)$/.test(args.path) ? pictures[/mp4$/.test(args.path) ? 3 : 7] : null); }
      if (cmd === 'app_icon' && /Downloads\\//.test(args.path)) return Promise.resolve(window.__fileIcon(args.path));
      return old(cmd, args);
    };
    // A plain page in the colour people know each kind by.
    window.__fileIcon = (path) => { const ext = path.split('.').pop(); const colour = { pdf: '#d64545', fig: '#a259ff', docx: '#2b6cd4', xlsx: '#1d8a4e', zip: '#d9a441', txt: '#8a8f98' }[ext]; if (!colour) return null;
      return 'data:image/svg+xml,' + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 48 48'><path d='M12 4h16l10 10v26a4 4 0 0 1-4 4H12a4 4 0 0 1-4-4V8a4 4 0 0 1 4-4Z' fill='#fbfbfd' stroke='#c9ccd3'/><path d='M28 4v7a3 3 0 0 0 3 3h7Z' fill='#dfe2e8'/><rect x='8' y='26' width='30' height='13' fill='" + colour + "'/><text x='23' y='36' font-family='Inter,sans-serif' font-size='9' font-weight='700' fill='#fff' text-anchor='middle'>" + ext.toUpperCase() + "</text></svg>"); };
  })();`;
}
export const COVER = `data:image/svg+xml;base64,${Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff9a5a"/><stop offset=".55" stop-color="#e2437a"/><stop offset="1" stop-color="#5b2bb5"/></linearGradient></defs><rect width="64" height="64" fill="url(#a)"/><circle cx="44" cy="22" r="9" fill="#ffd9a8" opacity=".9"/><path d="M0 48 18 34l12 9 14-12 20 15v10H0Z" fill="#2a1747" opacity=".75"/></svg>').toString('base64')}`;
export const SONG = { title: 'Golden Hour', artist: 'Sample Artist', playing: true, art_id: 'sample', thumb: COVER, position_ms: 74000, duration_ms: 212000, can_seek: true, source: 'spotify.exe' };

/* App icon: the brand mark in white on a squircle of the brand colour. */
export function brandIcon(icon, bg) {
  const hex = bg || `#${icon.hex}`;
  const dark = parseInt(hex.slice(1), 16) < 0x202020;
  const fill = dark ? '#232327' : hex;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset=".55" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><rect x="4" y="4" width="88" height="88" rx="22" fill="${fill}"/><rect x="4" y="4" width="88" height="88" rx="22" fill="url(#s)"/><g transform="translate(24 24) scale(2)" fill="#fff"><path d="${icon.path}"/></g></svg>`;
  return `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}`;
}
export const APPS = {
  chrome: ['Google Chrome', si.siGooglechrome], spotify: ['Spotify', si.siSpotify], discord: ['Discord', si.siDiscord],
  figma: ['Figma', si.siFigma], notion: ['Notion', si.siNotion], obsidian: ['Obsidian', si.siObsidian],
  github: ['GitHub Desktop', si.siGithub], steam: ['Steam', si.siSteam], blender: ['Blender', si.siBlender],
  whatsapp: ['WhatsApp', si.siWhatsapp], telegram: ['Telegram', si.siTelegram], vlc: ['VLC', si.siVlcmediaplayer],
  code: ['VSCodium', si.siVscodium], claude: ['Claude', si.siClaude],
};
export const pathOf = (key) => `C:/Program Files/${APPS[key][0].replace(/ /g, '')}/${key}.exe`;
export const icons = Object.fromEntries(Object.keys(APPS).map((k) => [pathOf(k), brandIcon(APPS[k][1])]));
export const app = (key, style) => ({ id: `app-${key}`, kind: 'app', name: APPS[key][0], path: pathOf(key), ...(style ? { style } : {}) });

/** A drawn pointer that follows the mouse: recorded video has no cursor. */
export const CURSOR = '<svg width="26" height="34" viewBox="0 0 13 17"><path d="M1 1v14l3.6-3.4 2.4 5 2.2-1-2.4-4.9H12Z" fill="#000" stroke="#fff" stroke-width="1"/></svg>';
