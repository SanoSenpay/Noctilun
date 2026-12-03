// Deterministic, beautiful vector SVG avatars for all mock contacts and users
// Zero network dependencies, instant rendering, never fails to load in Tauri webview

export function getAvatarSvg(username: string): string {
  const name = username.trim();
  const lower = name.toLowerCase();

  if (lower.includes('sano')) {
    // SanoSenpai: Dark anime portrait with crimson accents and black bangs
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_sano" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#2d1219"/>
          <stop offset="100%" stop-color="#0f0709"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_sano)"/>
      <circle cx="50" cy="46" r="24" fill="#18181b"/>
      <!-- Hair & Face -->
      <path d="M 28 42 C 28 26 72 26 72 42 C 72 58 64 68 50 68 C 36 68 28 58 28 42 Z" fill="#18181b"/>
      <ellipse cx="50" cy="48" rx="15" ry="17" fill="#fbd38d"/>
      <!-- Anime Bangs -->
      <polygon points="34,36 40,48 44,38 50,52 54,39 60,49 66,36 62,28 38,28" fill="#09090b"/>
      <!-- Eyes with crimson tint -->
      <ellipse cx="43" cy="48" rx="2.5" ry="3.5" fill="#ef4444"/>
      <ellipse cx="57" cy="48" rx="2.5" ry="3.5" fill="#ef4444"/>
      <circle cx="44" cy="47" r="1" fill="#ffffff"/>
      <circle cx="58" cy="47" r="1" fill="#ffffff"/>
      <!-- Collar/Clothes -->
      <path d="M 28 84 Q 50 72 72 84 L 78 100 L 22 100 Z" fill="#450a0a"/>
      <polygon points="50,78 44,94 56,94" fill="#991b1b"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('viron') || lower.includes('vireon')) {
    // VireonShop / Vironshop: Cool cobalt blue & silver haired merchant avatar
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_viron" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#1e1e38"/>
          <stop offset="100%" stop-color="#0b0b18"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_viron)"/>
      <circle cx="50" cy="46" r="24" fill="#3b82f6"/>
      <!-- Silver/White hair back -->
      <path d="M 26 44 C 26 24 74 24 74 44 C 74 60 66 70 50 70 C 34 70 26 60 26 44 Z" fill="#94a3b8"/>
      <ellipse cx="50" cy="48" rx="15" ry="17" fill="#fed7aa"/>
      <!-- Silver bangs -->
      <polygon points="32,38 38,50 44,40 50,54 56,40 62,50 68,38 64,28 36,28" fill="#cbd5e1"/>
      <!-- Electric blue eyes -->
      <ellipse cx="43" cy="48" rx="2.5" ry="3.5" fill="#38bdf8"/>
      <ellipse cx="57" cy="48" rx="2.5" ry="3.5" fill="#38bdf8"/>
      <circle cx="44" cy="47" r="1" fill="#ffffff"/>
      <circle cx="58" cy="47" r="1" fill="#ffffff"/>
      <!-- Indigo jacket -->
      <path d="M 28 84 Q 50 70 72 84 L 80 100 L 20 100 Z" fill="#1e1b4b"/>
      <polygon points="50,78 44,94 56,94" fill="#38bdf8"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('dennix')) {
    // Pink anime girl avatar
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_pink" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#fda4af"/>
          <stop offset="100%" stop-color="#f43f5e"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_pink)"/>
      <!-- Hair back -->
      <circle cx="50" cy="48" r="26" fill="#fb7185"/>
      <ellipse cx="50" cy="50" rx="16" ry="17" fill="#fed7aa"/>
      <!-- Bangs -->
      <polygon points="32,40 40,54 46,42 50,56 56,42 62,54 68,40 64,30 36,30" fill="#f43f5e"/>
      <!-- Eyes -->
      <ellipse cx="43" cy="50" rx="3" ry="4" fill="#9f1239"/>
      <ellipse cx="57" cy="50" rx="3" ry="4" fill="#9f1239"/>
      <circle cx="44" cy="48" r="1.2" fill="#fff"/>
      <circle cx="58" cy="48" r="1.2" fill="#fff"/>
      <!-- Body -->
      <path d="M 28 86 Q 50 72 72 86 L 78 100 L 22 100 Z" fill="#ffe4e6"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('daniy')) {
    // Cute cat / chibi avatar
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_cat" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#38bdf8"/>
          <stop offset="100%" stop-color="#0284c7"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_cat)"/>
      <!-- Cat Ears -->
      <polygon points="30,42 24,20 44,30" fill="#f8fafc"/>
      <polygon points="32,40 27,24 41,31" fill="#f472b6"/>
      <polygon points="70,42 76,20 56,30" fill="#f8fafc"/>
      <polygon points="68,40 73,24 59,31" fill="#f472b6"/>
      <!-- Cat Face -->
      <circle cx="50" cy="54" r="24" fill="#f8fafc"/>
      <!-- Eyes -->
      <ellipse cx="42" cy="52" rx="3" ry="4" fill="#0f172a"/>
      <ellipse cx="58" cy="52" rx="3" ry="4" fill="#0f172a"/>
      <circle cx="43" cy="50" r="1.2" fill="#fff"/>
      <circle cx="59" cy="50" r="1.2" fill="#fff"/>
      <!-- Nose & mouth -->
      <polygon points="50,58 48,56 52,56" fill="#f43f5e"/>
      <path d="M 46 61 Q 50 64 54 61" stroke="#475569" stroke-width="1.5" fill="none"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('qowss')) {
    // Dark knight / steel helmet avatar
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_steel" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#334155"/>
          <stop offset="100%" stop-color="#0f172a"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_steel)"/>
      <!-- Helmet -->
      <rect x="30" y="30" width="40" height="42" rx="14" fill="#475569"/>
      <!-- Visor slit -->
      <rect x="34" y="44" width="32" height="6" rx="2" fill="#020617"/>
      <rect x="42" y="45" width="16" height="4" rx="1" fill="#38bdf8"/>
      <!-- Armor shoulders -->
      <path d="M 22 84 Q 50 70 78 84 L 84 100 L 16 100 Z" fill="#1e293b"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('alina')) {
    // Blonde anime girl
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_alina" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#fef08a"/>
          <stop offset="100%" stop-color="#ca8a04"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_alina)"/>
      <!-- Hair back -->
      <circle cx="50" cy="48" r="26" fill="#fde047"/>
      <ellipse cx="50" cy="50" rx="16" ry="17" fill="#fed7aa"/>
      <!-- Bangs -->
      <polygon points="32,40 40,54 46,42 50,56 56,42 62,54 68,40 64,30 36,30" fill="#eab308"/>
      <!-- Eyes -->
      <ellipse cx="43" cy="50" rx="3" ry="4" fill="#1e3a8a"/>
      <ellipse cx="57" cy="50" rx="3" ry="4" fill="#1e3a8a"/>
      <circle cx="44" cy="48" r="1.2" fill="#fff"/>
      <circle cx="58" cy="48" r="1.2" fill="#fff"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('dinochka')) {
    // Blue gaming crest
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_dino" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#1e1b4b"/>
          <stop offset="100%" stop-color="#312e81"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_dino)"/>
      <!-- Crest shield -->
      <path d="M 50 24 L 72 32 L 66 66 L 50 78 L 34 66 L 28 32 Z" fill="#4338ca" stroke="#818cf8" stroke-width="2"/>
      <text x="50" y="55" fill="#ffffff" font-size="14" font-weight="bold" font-family="sans-serif" text-anchor="middle">PvP</text>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('xairy')) {
    // Boy portrait
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_xairy" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#f97316"/>
          <stop offset="100%" stop-color="#c2410c"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_xairy)"/>
      <circle cx="50" cy="46" r="22" fill="#78350f"/>
      <ellipse cx="50" cy="50" rx="15" ry="17" fill="#fed7aa"/>
      <polygon points="34,38 42,48 48,39 54,49 60,39 66,48 64,30 36,30" fill="#92400e"/>
      <ellipse cx="44" cy="50" rx="2.5" ry="3.5" fill="#451a03"/>
      <ellipse cx="56" cy="50" rx="2.5" ry="3.5" fill="#451a03"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('nikita')) {
    // Cyber blue warrior
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_nik" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#0284c7"/>
          <stop offset="100%" stop-color="#0f172a"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_nik)"/>
      <polygon points="50,25 72,40 68,68 50,78 32,68 28,40" fill="#0369a1" stroke="#38bdf8" stroke-width="2"/>
      <circle cx="50" cy="50" r="10" fill="#38bdf8"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  if (lower.includes('crispy')) {
    // Warm fox avatar
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
      <defs>
        <linearGradient id="bg_crisp" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#ea580c"/>
          <stop offset="100%" stop-color="#9a3412"/>
        </linearGradient>
      </defs>
      <circle cx="50" cy="50" r="50" fill="url(#bg_crisp)"/>
      <!-- Fox ears -->
      <polygon points="28,44 20,22 42,32" fill="#fff"/>
      <polygon points="30,42 24,26 39,33" fill="#ea580c"/>
      <polygon points="72,44 80,22 58,32" fill="#fff"/>
      <polygon points="70,42 76,26 61,33" fill="#ea580c"/>
      <!-- Fox muzzle -->
      <polygon points="26,44 74,44 50,76" fill="#f97316"/>
      <polygon points="36,54 64,54 50,74" fill="#ffffff"/>
      <circle cx="50" cy="72" r="3" fill="#18181b"/>
      <ellipse cx="40" cy="48" rx="2.5" ry="3.5" fill="#18181b"/>
      <ellipse cx="60" cy="48" rx="2.5" ry="3.5" fill="#18181b"/>
    </svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  // Default vibrant geometric gradient avatar
  const palettes = [
    ['#6366f1', '#4338ca'],
    ['#3b82f6', '#1d4ed8'],
    ['#06b6d4', '#0e7490'],
    ['#10b981', '#047857'],
    ['#ec4899', '#be185d'],
    ['#8b5cf6', '#6d28d9'],
    ['#f59e0b', '#b45309'],
  ];
  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = name.charCodeAt(i) + ((hash << 5) - hash);
  }
  const colorPair = palettes[Math.abs(hash) % palettes.length];
  const initial = name ? name[0].toUpperCase() : '?';

  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
    <defs>
      <linearGradient id="bg_dyn_${Math.abs(hash)}" x1="0%" y1="0%" x2="100%" y2="100%">
        <stop offset="0%" stop-color="${colorPair[0]}"/>
        <stop offset="100%" stop-color="${colorPair[1]}"/>
      </linearGradient>
    </defs>
    <circle cx="50" cy="50" r="50" fill="url(#bg_dyn_${Math.abs(hash)})"/>
    <text x="50" y="62" fill="#ffffff" font-size="38" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-weight="600" text-anchor="middle">${initial}</text>
  </svg>`;

  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

export function resolveAvatarUrl(username: string, rawUrl?: string | null): string {
  if (rawUrl && rawUrl.trim() && !rawUrl.includes('null') && !rawUrl.includes('undefined')) {
    return rawUrl;
  }
  return getAvatarSvg(username);
}
