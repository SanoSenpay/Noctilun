// ui/src/lib/banners.svelte.ts
// Foxen Banner Catalog & User Profile Banner Service with Persistent Anti-Spam TTL Cache

import { invoke } from '@tauri-apps/api/core';
import rawCatalog from './banners-catalog.json';
import rawProfiles from './public_profiles.json';

export interface FoxenBannerItem {
  id: string;
  canonicalId?: string;
  category: string;
  title: string;
  author?: string;
  foxen_id?: string;
  url: string;
  preview: string;
  previewImage?: string;
}

export interface FoxenProfileRecord {
  foxen_id?: string;
  fp_user_id?: number | null;
  fp_user?: string | null;
  avatar_url?: string | null;
  banner_id?: string | null;
  banner_url?: string | null;
  description?: string | null;
  nickname_effect?: any;
  custom_emoji?: string | null;
  is_premium?: boolean;
}

const BANNER_USER_CACHE_KEY = 'noctilun_foxen_banners_cache_v1';
const PUBLIC_PROFILES_CACHE_KEY = 'noctilun_foxen_public_profiles_ts';
const CATALOG_CACHE_KEY = 'noctilun_foxen_catalog_cache_v1';

// Importance-tier TTLs to prevent backend spam on tab switching
const USER_BANNER_TTL_MS = 30 * 60 * 1000; // 30 minutes (rare changes, occasional experiments)
const PUBLIC_PROFILES_TTL_MS = 30 * 60 * 1000; // 30 minutes
const CATALOG_TTL_MS = 6 * 60 * 60 * 1000; // 6 hours (nearly static catalog)

interface BannerCacheEntry {
  url: string;
  ts: number;
}

class BannersService {
  categories = $state<string[]>([
    'Тёмные',
    'Светлые',
    'Анимированные',
    'Серые',
    'Аниме',
    'Прочее',
  ]);

  banners = $state<FoxenBannerItem[]>([]);
  userBanners = $state<Record<string, string>>({}); // userId/username -> resolved banner_url
  userDescriptions = $state<Record<string, string>>({}); // userId/username -> Foxen profile description
  private userBannerCache = new Map<string, BannerCacheEntry>();
  private inFlightUsers = new Map<string, Promise<string | null>>();
  private inFlightPublicProfiles: Promise<void> | null = null;
  private lastPublicProfilesSyncTs = 0;

  constructor() {
    this.initCatalog();
    this.initProfiles();
    this.loadPersistentBannerCache();
    if (typeof window !== 'undefined') {
      try {
        window.localStorage.removeItem('noctilun_user_banners');
      } catch (_) {}
      void this.syncLivePublicProfiles();
    }
  }

  private initCatalog() {
    try {
      if (typeof window !== 'undefined' && window.localStorage) {
        const cachedRaw = localStorage.getItem(CATALOG_CACHE_KEY);
        if (cachedRaw) {
          const parsed = JSON.parse(cachedRaw);
          if (parsed?.banners?.length > 0) {
            this.banners = parsed.banners;
            if (parsed.categories?.length) this.categories = parsed.categories;
            return;
          }
        }
      }
      const cat = rawCatalog as { categories?: string[]; banners?: FoxenBannerItem[] };
      if (cat.categories && cat.categories.length > 0) {
        this.categories = cat.categories;
      }
      if (cat.banners && cat.banners.length > 0) {
        this.banners = cat.banners;
      }
    } catch (e) {
      console.warn('[BannersService] Failed to parse banners-catalog.json:', e);
    }
  }

  private applyProfileRecords(
    data: any,
    nextBanners: Record<string, string>,
    nextDescriptions: Record<string, string>
  ) {
    if (!data || typeof data !== 'object') return;

    const recordProfile = (rec: any, explicitKey?: string) => {
      if (!rec || typeof rec !== 'object') return;
      const keys = new Set<string>();
      if (explicitKey) keys.add(explicitKey.trim().toLowerCase());
      if (rec.fp_user_id) keys.add(String(rec.fp_user_id).trim().toLowerCase());
      if (rec.fp_user) {
        const u = String(rec.fp_user).trim().toLowerCase();
        keys.add(u);
        const cleanU = u.replace(/[\s_\-]+/g, '');
        if (cleanU) keys.add(cleanU);
      }
      if (rec.foxen_id) keys.add(String(rec.foxen_id).trim().toLowerCase());

      const urlVal = this.resolveBannerUrl(rec.banner_url || rec.banner_id || rec.bannerId);
      if (urlVal) {
        for (const k of keys) {
          if (k) nextBanners[k] = urlVal;
        }
      }
      const desc = typeof rec.description === 'string' ? rec.description.trim() : '';
      if (desc) {
        for (const k of keys) {
          if (k) nextDescriptions[k] = desc;
        }
      }
    };

    if (Array.isArray(data.profiles)) {
      for (const rec of data.profiles) recordProfile(rec);
    } else if (data.profiles && typeof data.profiles === 'object') {
      for (const rec of Object.values<any>(data.profiles)) recordProfile(rec);
    }

    if (data.by_fp_id && typeof data.by_fp_id === 'object') {
      for (const [fpId, rec] of Object.entries<any>(data.by_fp_id)) recordProfile(rec, fpId);
    }
    if (data.by_username && typeof data.by_username === 'object') {
      for (const [uname, rec] of Object.entries<any>(data.by_username)) recordProfile(rec, uname);
    }
    if (data.by_foxen_id && typeof data.by_foxen_id === 'object') {
      for (const [fid, rec] of Object.entries<any>(data.by_foxen_id)) recordProfile(rec, fid);
    }

    for (const [key, val] of Object.entries<any>(data)) {
      if (
        key.startsWith('_') ||
        key === 'profiles' ||
        key === 'by_fp_id' ||
        key === 'by_username' ||
        key === 'by_foxen_id'
      ) {
        continue;
      }
      recordProfile(val, key);
    }
  }

  private initProfiles() {
    try {
      const dict: Record<string, string> = {};
      const descDict: Record<string, string> = {};
      this.applyProfileRecords(rawProfiles, dict, descDict);
      this.userBanners = dict;
      this.userDescriptions = descDict;
    } catch (e) {
      console.warn('[BannersService] Failed to parse public_profiles.json:', e);
    }
  }

  private loadPersistentBannerCache() {
    if (typeof window === 'undefined' || !window.localStorage) return;
    try {
      const raw = localStorage.getItem(BANNER_USER_CACHE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Record<string, BannerCacheEntry>;
        const now = Date.now();
        const nextDict = { ...this.userBanners };
        for (const [k, entry] of Object.entries(parsed)) {
          if (!entry?.url || !entry.ts) continue;
          const normalizedUrl = this.resolveBannerUrl(entry.url);
          if (!normalizedUrl) continue;
          if (now - entry.ts < USER_BANNER_TTL_MS) {
            this.userBannerCache.set(k, { url: normalizedUrl, ts: entry.ts });
          }
          nextDict[k] = normalizedUrl;
        }
        this.userBanners = nextDict;
      }

      const ppTsRaw = localStorage.getItem(PUBLIC_PROFILES_CACHE_KEY);
      if (ppTsRaw) {
        this.lastPublicProfilesSyncTs = Number(ppTsRaw) || 0;
      }
    } catch (_) {}
  }

  private savePersistentBannerCache() {
    if (typeof window === 'undefined' || !window.localStorage) return;
    try {
      const out: Record<string, BannerCacheEntry> = {};
      for (const [k, v] of this.userBannerCache.entries()) {
        out[k] = v;
      }
      localStorage.setItem(BANNER_USER_CACHE_KEY, JSON.stringify(out));
    } catch (_) {}
  }

  public resolveBannerUrl(raw?: string | null): string | null {
    if (!raw) return null;
    const trimmed = String(raw).trim();
    if (!trimmed) return null;

    // Legacy GitHub FoxenThemes FXNB-*.jpg URLs 404 after migration to cdn.foxen.site
    const legacyGithubMatch = trimmed.match(/raw\.githubusercontent\.com\/SanoSenpay\/FoxenThemes\/.*?(FXNB-\d+)/i);
    if (legacyGithubMatch) {
      const canonical = legacyGithubMatch[1].toUpperCase();
      const found = this.findBannerByUrl(canonical);
      return found ? found.url || found.preview : `https://cdn.foxen.site/download/Catalog/Banners/${canonical}.png`;
    }

    if (/^(https?:|data:|blob:|\/)/i.test(trimmed)) return trimmed;

    const lower = trimmed.toLowerCase();
    const upper = trimmed.toUpperCase();
    const found = this.banners.find(
      (b) =>
        b.id.toLowerCase() === lower ||
        (b.canonicalId && b.canonicalId.toLowerCase() === lower)
    );
    if (found) return found.url || found.preview;

    if (/^FXNB-\d+$/i.test(trimmed)) {
      return `https://cdn.foxen.site/download/Catalog/Banners/${upper}.png`;
    }
    if (/\.(gif|png|jpe?g|webp)$/i.test(trimmed)) {
      return `https://cdn.foxen.site/download/Catalog/Banners/${trimmed}`;
    }
    return `https://cdn.foxen.site/download/Catalog/Banners/${trimmed}.png`;
  }

  public getBannerUrlById(bannerId: string): string | null {
    return this.resolveBannerUrl(bannerId);
  }

  public getBannerForUser(userIdOrName?: string | number | null): string | null {
    if (!userIdOrName) return null;
    const key = String(userIdOrName).trim().toLowerCase();
    if (!key) return null;
    const clean = key.replace(/[\s_\-]+/g, '');
    const raw = this.userBanners[key] || (clean ? this.userBanners[clean] : undefined);
    return raw ? this.resolveBannerUrl(raw) : null;
  }

  public getDescriptionForUser(userIdOrName?: string | number | null): string | null {
    if (!userIdOrName) return null;
    const key = String(userIdOrName).trim().toLowerCase();
    if (!key) return null;
    const clean = key.replace(/[\s_\-]+/g, '');
    return this.userDescriptions[key] || (clean ? this.userDescriptions[clean] : null) || null;
  }

  public async syncLivePublicProfiles(force = false): Promise<void> {
    const now = Date.now();
    if (!force && this.lastPublicProfilesSyncTs && now - this.lastPublicProfilesSyncTs < PUBLIC_PROFILES_TTL_MS) {
      return;
    }
    if (this.inFlightPublicProfiles) {
      return this.inFlightPublicProfiles;
    }

    this.inFlightPublicProfiles = (async () => {
      // Load main first (historical populated profiles), then data (latest cron snapshot)
      // so non-null banners from either branch are preserved.
      const urls = [
        'https://raw.githubusercontent.com/SanoSenpay/Foxen/main/public_profiles.json',
        'https://cdn.jsdelivr.net/gh/SanoSenpay/Foxen@main/public_profiles.json',
        'https://raw.githubusercontent.com/SanoSenpay/Foxen/data/public_profiles.json',
        'https://cdn.jsdelivr.net/gh/SanoSenpay/Foxen@data/public_profiles.json',
      ];
      const nextBanners: Record<string, string> = { ...this.userBanners };
      const nextDescriptions: Record<string, string> = { ...this.userDescriptions };
      let loadedAny = false;
      let loadedMain = false;
      let loadedData = false;

      for (const url of urls) {
        const isMain = url.includes('/main/') || url.includes('@main/');
        const isData = url.includes('/data/') || url.includes('@data/');
        if (isMain && loadedMain) continue;
        if (isData && loadedData) continue;

        try {
          const fetchUrl = url.includes('raw.githubusercontent.com') ? `${url}?_t=${now}` : url;
          const res = await fetch(fetchUrl, { cache: 'no-store' });
          if (!res.ok) continue;
          const data = await res.json();
          this.applyProfileRecords(data, nextBanners, nextDescriptions);
          loadedAny = true;
          if (isMain) loadedMain = true;
          if (isData) loadedData = true;
        } catch (_) {}
      }

      if (loadedAny) {
        this.userBanners = nextBanners;
        this.userDescriptions = nextDescriptions;
        this.lastPublicProfilesSyncTs = Date.now();
        try {
          localStorage.setItem(PUBLIC_PROFILES_CACHE_KEY, String(this.lastPublicProfilesSyncTs));
        } catch (_) {}
      }
    })();

    try {
      await this.inFlightPublicProfiles;
    } finally {
      this.inFlightPublicProfiles = null;
    }
  }

  public async syncUserBannerFromRemote(
    userId?: string | number | null,
    username?: string | null,
    force = false
  ): Promise<string | null> {
    const idKey = userId ? String(userId).trim().toLowerCase() : '';
    const nameKey = username ? String(username).trim().toLowerCase() : '';
    const cacheKey = idKey || nameKey;
    if (!cacheKey) return null;

    const now = Date.now();
    const cached = this.userBannerCache.get(cacheKey);
    if (!force && cached && now - cached.ts < USER_BANNER_TTL_MS) {
      return cached.url;
    }

    const existingReq = this.inFlightUsers.get(cacheKey);
    if (existingReq) return existingReq;

    const reqPromise = (async () => {
      let resolvedUrl: string | null = null;

      // 1) CORS-free Rust fetch against api.foxen.site Cloudflare KV + /api/users
      try {
        const remote = await invoke<{
          banner_id?: string | null;
          banner_url?: string | null;
          description?: string | null;
        }>('foxen_fetch_user_profile', {
          userId: userId ? String(userId) : '',
          username: username || null,
        });
        resolvedUrl = this.resolveBannerUrl(remote?.banner_url || remote?.banner_id);
        const remoteDesc = typeof remote?.description === 'string' ? remote.description.trim() : '';
        if (remoteDesc) {
          const nextDesc = { ...this.userDescriptions };
          if (idKey) nextDesc[idKey] = remoteDesc;
          if (nameKey) nextDesc[nameKey] = remoteDesc;
          this.userDescriptions = nextDesc;
        }
      } catch (_) {}

      // 2) Fallback: GitHub public_profiles.json (30-min cached)
      if (!resolvedUrl) {
        await this.syncLivePublicProfiles(force);
        resolvedUrl = this.getBannerForUser(idKey) || this.getBannerForUser(nameKey);
      }

      if (resolvedUrl) {
        const ts = Date.now();
        const next = { ...this.userBanners };
        if (idKey) {
          next[idKey] = resolvedUrl;
          this.userBannerCache.set(idKey, { url: resolvedUrl, ts });
        }
        if (nameKey) {
          next[nameKey] = resolvedUrl;
          this.userBannerCache.set(nameKey, { url: resolvedUrl, ts });
        }
        this.userBanners = next;
        this.savePersistentBannerCache();
      }

      return resolvedUrl || this.getBannerForUser(idKey) || this.getBannerForUser(nameKey);
    })();

    this.inFlightUsers.set(cacheKey, reqPromise);
    try {
      return await reqPromise;
    } finally {
      this.inFlightUsers.delete(cacheKey);
    }
  }

  public extractBannerId(raw?: string | null): string | null {
    if (!raw) return null;
    const match = String(raw).match(/(FXNB-\d+)/i);
    if (match) return match[1].toUpperCase();
    const matched = this.findBannerByUrl(raw);
    if (matched) return (matched.canonicalId || matched.id).toUpperCase();
    return null;
  }

  public isSameBanner(a?: string | null, b?: string | null): boolean {
    if (!a || !b) return false;
    const cleanA = a.trim().toLowerCase();
    const cleanB = b.trim().toLowerCase();
    if (cleanA === cleanB) return true;
    const idA = this.extractBannerId(a);
    const idB = this.extractBannerId(b);
    return Boolean(idA && idB && idA === idB);
  }

  public async saveBannerToFoxen(bannerId?: string | null): Promise<{ ok: boolean; error?: string }> {
    try {
      await invoke('foxen_save_profile_banner', { bannerId: bannerId || null });
      return { ok: true };
    } catch (err: any) {
      return { ok: false, error: String(err?.message || err || 'Не удалось сохранить баннер в Foxen') };
    }
  }

  public findBannerByUrl(url?: string | null): FoxenBannerItem | null {
    if (!url) return null;
    const clean = url.trim().toLowerCase();
    const idMatch = clean.match(/(fxnb-\d+)/i)?.[1]?.toLowerCase() || null;
    return (
      this.banners.find(
        (b) =>
          (b.url && b.url.toLowerCase() === clean) ||
          (b.preview && b.preview.toLowerCase() === clean) ||
          b.id.toLowerCase() === clean ||
          (b.canonicalId && b.canonicalId.toLowerCase() === clean) ||
          (idMatch !== null &&
            (b.id.toLowerCase() === idMatch || b.canonicalId?.toLowerCase() === idMatch))
      ) || null
    );
  }

  public setBannerForUser(
    userIdOrName: string | number,
    bannerUrl: string,
    username?: string | null
  ) {
    const resolved = this.resolveBannerUrl(bannerUrl) || bannerUrl;
    const ts = Date.now();
    const next = { ...this.userBanners };
    const key = String(userIdOrName).trim().toLowerCase();
    if (key) {
      next[key] = resolved;
      this.userBannerCache.set(key, { url: resolved, ts });
    }
    if (username) {
      const nameKey = String(username).trim().toLowerCase();
      if (nameKey) {
        next[nameKey] = resolved;
        this.userBannerCache.set(nameKey, { url: resolved, ts });
      }
    }
    this.userBanners = next;
    this.savePersistentBannerCache();
  }

  public clearBannerForUser(userIdOrName?: string | number | null, username?: string | null) {
    const next = { ...this.userBanners };
    if (userIdOrName) {
      const k = String(userIdOrName).trim().toLowerCase();
      delete next[k];
      this.userBannerCache.delete(k);
    }
    if (username) {
      const k = String(username).trim().toLowerCase();
      delete next[k];
      this.userBannerCache.delete(k);
    }
    this.userBanners = next;
    this.savePersistentBannerCache();
  }

  public async syncRemoteCatalog(force = false): Promise<void> {
    if (typeof window !== 'undefined' && window.localStorage && !force) {
      try {
        const cachedRaw = localStorage.getItem(CATALOG_CACHE_KEY);
        if (cachedRaw) {
          const parsed = JSON.parse(cachedRaw);
          if (parsed?.ts && Date.now() - parsed.ts < CATALOG_TTL_MS) return;
        }
      } catch (_) {}
    }

    const sources = [
      'https://cdn.foxen.site/download/Catalog/Banners/banners-catalog.json',
      'https://raw.githubusercontent.com/SanoSenpay/Foxen/main/content/banners-catalog.json',
    ];
    for (const src of sources) {
      try {
        const res = await fetch(src);
        if (res.ok) {
          const data = await res.json();
          if (data.banners && data.banners.length > 0) {
            this.banners = data.banners;
            if (data.categories) this.categories = data.categories;
            try {
              localStorage.setItem(
                CATALOG_CACHE_KEY,
                JSON.stringify({
                  ts: Date.now(),
                  categories: this.categories,
                  banners: this.banners,
                })
              );
            } catch (_) {}
            return;
          }
        }
      } catch (_) {}
    }
  }
}

export const bannersService = new BannersService();
