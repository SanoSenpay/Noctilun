export interface Env {
  GITHUB_REPO: string;
  PUBLIC_BASE_URL: string;
  INSTALLER_TAG: string;
  INSTALLER_FILENAME: string;
}

const SAFE_SEGMENT = /^[A-Za-z0-9._-]{1,120}$/;

async function fetchWithEdgeCache(
  requestUrl: string,
  ttlSeconds: number,
  headers: Record<string, string> = {}
): Promise<Response> {
  const cache = caches.default;
  const cacheKey = new Request(requestUrl, { method: "GET" });
  const cached = await cache.match(cacheKey);
  if (cached) return cached;

  const upstream = await fetch(requestUrl, {
    headers: {
      "User-Agent": "Noctilun-Cloudflare-Proxy/1.0",
      ...headers,
    },
    redirect: "follow",
  });

  if (!upstream.ok) {
    return new Response(`Upstream error: ${upstream.status}`, { status: upstream.status });
  }

  const resp = new Response(upstream.body, upstream);
  resp.headers.set("Cache-Control", `public, max-age=${ttlSeconds}`);
  resp.headers.set("Access-Control-Allow-Origin", "*");
  await cache.put(cacheKey, resp.clone());
  return resp;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return new Response("Method Not Allowed", { status: 405 });
    }

    const url = new URL(request.url);
    const path = url.pathname.replace(/^\/noctilun/, "");
    const repo = env.GITHUB_REPO || "SanoSenpay/Noctilun";
    const base = (env.PUBLIC_BASE_URL || "https://api.foxen.site/noctilun").replace(/\/+$/, "");

    // 1. Manifest endpoint: /noctilun/latest.json (cached 5 min)
    if (path === "/latest.json" || path === "/latest.json/") {
      const ghUrl = `https://github.com/${repo}/releases/latest/download/latest.json`;
      const upstream = await fetchWithEdgeCache(ghUrl, 300, { Accept: "application/json" });
      if (!upstream.ok) return upstream;

      const manifest: any = await upstream.json();
      const version = String(manifest?.version || "").replace(/^v/i, "");
      if (manifest?.platforms && typeof manifest.platforms === "object" && version) {
        for (const key of Object.keys(manifest.platforms)) {
          const asset = manifest.platforms[key];
          if (asset && typeof asset.url === "string") {
            const fileName = asset.url.split("/").pop();
            if (fileName && SAFE_SEGMENT.test(fileName)) {
              asset.fallbackUrl = asset.fallbackUrl || asset.url;
              asset.url = `${base}/download/v${version}/${fileName}`;
            }
          }
        }
      }

      return new Response(JSON.stringify(manifest, null, 2), {
        status: 200,
        headers: {
          "Content-Type": "application/json; charset=utf-8",
          "Cache-Control": "public, max-age=300",
          "Access-Control-Allow-Origin": "*",
        },
      });
    }

    // 2. Immutable asset download proxy: /noctilun/download/<tag>/<filename>
    const dlMatch = path.match(/^\/download\/([^/]+)\/([^/]+)$/);
    if (dlMatch) {
      const tag = dlMatch[1];
      const file = dlMatch[2];
      if (!SAFE_SEGMENT.test(tag) || !SAFE_SEGMENT.test(file)) {
        return new Response("Invalid asset path", { status: 400 });
      }
      const ghAssetUrl = `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(file)}`;
      return fetchWithEdgeCache(ghAssetUrl, 31536000);
    }

    // 3. Static web installer endpoint: /noctilun/NoctilunSetup.exe
    if (path === "/NoctilunSetup.exe" || path === "/setup.exe") {
      const tag = env.INSTALLER_TAG || "installer-latest";
      const file = env.INSTALLER_FILENAME || "NoctilunSetup.exe";
      const ghInstallerUrl = `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(file)}`;
      const resp = await fetchWithEdgeCache(ghInstallerUrl, 3600);
      if (!resp.ok) return resp;
      const out = new Response(resp.body, resp);
      out.headers.set("Content-Disposition", `attachment; filename="${file}"`);
      return out;
    }

    return new Response("Not Found", { status: 404 });
  },
};
