# Notix

[English](README.md) · **Türkçe**

Proje notları / yapılacaklar. Masaüstü uygulaması, tamamen local, hesap yok.
![Demo](docs/demo.gif)

Kaynak veri **`notes/<proje>.md`** — düz markdown, `- [ ]` / `- [x]`.
Dolayısıyla AI ajanları (Claude Code vb.) hiçbir entegrasyon olmadan listeyi
okuyup işleri işaretleyebilir → [AGENTS.md](AGENTS.md).

## Çalıştırma

Masaüstündeki **Notix** kısayolu. Ya da:

```bash
npm install          # tek bağımlılık: electron
npm start            # masaüstü uygulaması
npm run server       # sadece sunucu, tarayıcıdan kullanmak için (127.0.0.1:4321)
npm test             # store testleri
npm run dist         # Windows kurulum dosyası → dist/Notix Setup x.y.z.exe
```

## Ortam değişkenleri

| | |
|---|---|
| `NOTIX_DIR` | not klasörü (varsayılan `./notes`; kurulu uygulamada `Belgeler/Notix`) |
| `NOTIX_HOME` | token ve ayar dosyasının yeri (varsayılan repo kökü; kurulu uygulamada userData) |
| `NOTIX_UPDATE_URL` | güncelleme denetimi için son sürüm JSON'u (varsayılan GitHub releases API) |
| `NOTIX_PORT` | varsayılan `4321` |
| `NOTIX_TOKEN` | varsayılan: `.notix-token` içinde otomatik üretilir |
| `NOTIX_BACKUP_MS` | otomatik yedek bekleme süresi, varsayılan `20000` |

## Pencere ve tepsi

Pencereyi kapatmak uygulamayı kapatmaz — tepsiye iner, böylece hızlı ekleme
kısayolu (`Control+Alt+N`) çalışmaya devam eder. Çıkış tepsi menüsünden.

## Tarih

Bir işe tarih vermek için satırın içine `@YYYY-MM-DD` yaz:
`- [ ] fatura öde @2026-09-15`. Tarihi bugün veya geçmiş olan açık işler soldaki
**Bugün** listesinde toplanır. AI ajanları da aynı kuralı kullanır → [AGENTS.md](AGENTS.md).

## Yedek

Not klasörü kendi git deposudur: her değişiklikten ~20 sn sonra tek commit atılır,
geçmiş ve geri alma bedava gelir (`git -C notes log`, `git -C notes checkout …`).
Uzak depo eklersen (`git -C notes remote add …`) yedek de olur. Kapatmak için
⌨ penceresindeki "Otomatik yedek". Git kurulu değilse sessizce atlanır.

Not klasörü olarak Notix'in açmadığı bir git deposu seçersen (içinde senin commit'lerin
varsa) otomatik yedek oraya dokunmaz ve ayarlarda uyarır. O depoda da yedek istiyorsan:
`git -C <not klasörü> config notix.backup true`.

Silinen projeler `notes/.trash/` altına taşınır, gerçekten silinmez.

## İki sürüm

Her release'te iki sürüm var, ikisi de aynı not klasörünü kullanır: **Electron** (kurulum
dosyası) ve **Rust** (kurulumsuz tek dosya, yerel arayüz — kaynak [`rust/`](rust/README.md)).

## AI ajanları (MCP)

Dosya erişimi olmayan istemciler (Claude Desktop, Cursor, ChatGPT…) için `mcp.js`
bir MCP sunucusudur. Hazır ayar: **⚙ Ayarlar → AI ajanları → MCP ayarını kopyala**,
istemcinin `mcpServers` ayarına yapıştır. Elle:
`claude mcp add notix -e NOTIX_DIR=<not klasörü> -- node <repo>/mcp.js`

## Görünüm

⚙ Ayarlar'dan: 9 dil (Türkçe, English, Deutsch, Español, Français, Português,
Русский, 日本語, 中文), 6 tema (koyu, açık, sistem, gece, kâğıt, orman) ve 8 vurgu rengi.

## Sonraya bırakılanlar

- **Mobil**: hesap/bulut olmadan ev dışından erişilemediği için ertelendi.
  Eklenince: sunucuyu `0.0.0.0`'a bağla + PWA manifest'i geri koy (LAN içi),
  ya da gerçek senkron istiyorsan bir hesap katmanı.

## Lisans

[MIT](LICENSE)
