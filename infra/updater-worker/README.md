# Noctilun Cloudflare Updater Worker

Проксирует и кэширует на Cloudflare Edge манифест обновлений `latest.json`, подписанные `.zip`-архивы обновлений и статический веб-установщик `NoctilunSetup.exe`.

## Зачем это нужно

1. Пользователям не приходится обращаться напрямую к `github.com` / `objects.githubusercontent.com` при проверке и скачивании обновлений.
2. Загрузчик `NoctilunSetup.exe` отдаётся с фиксированного URL `https://api.foxen.site/noctilun/NoctilunSetup.exe`, а его бинарник не пересобирается между релизами приложения — благодаря этому Windows SmartScreen накапливает репутацию на один неизменный SHA-256.

## Деплой

```bash
cd infra/updater-worker
npm install
npx wrangler login
npx wrangler deploy
```

После деплоя в Cloudflare Dashboard добавьте маршрут `api.foxen.site/noctilun/*` (или Custom Domain `api.foxen.site`).
