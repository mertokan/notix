# Notix (Rust)

Electron surumunun yaninda duran, tamamen Rust ikinci surum. Ayni `notes/` klasorunu
ve ayni kurallari kullanir (bkz. `../AGENTS.md`); iki uygulama ayni klasoru acabilir.

- `core/` — `notix-core`: `store.js`'in karsiligi (satir tabanli yazma, `expect` → 409,
  silme yok / `.trash`, bellek bolumu, otomatik git yedegi).
- `app/` — `notix` binary'si: egui masaustu uygulamasi (`ui/`), tepsi/kisayol/bildirim/dosya
  izleme (`desktop.rs`), ayarlar (`config.rs`, `%APPDATA%/notix-rs/config.json` — Electron'unkinden
  ayri, iki surum ayni anda acikken ayni kisayolu kapmasin), `notix --mcp` (`mcp.rs`).

Arayuzu otomatik dogrulama (ornek veriyle, kullanicinin klasorune dokunmadan):
`NOTIX_DIR=<tmp> NOTIX_HOME=<tmp> notix --shot <klasor>` ekranlarin PNG'sini ceker,
`--selftest` eklenirse etkilesim testlerini kosar.

## Derleme ve test

```bash
cd rust
cargo build --release          # → target/release/notix(.exe)
cargo test --workspace         # node + git varsa JS ile esdegerlik testleri de kosar
cargo clippy --workspace -- -D warnings
```

Esdegerlik testleri `node`'u cagirir: ayni girdi dosyalarinda `store.js` ile Rust cikti
karsilastirilir, ve kokteki `mcp.test.js` degistirilmeden Rust binary'sine karsi kosar
(`app/tests/mcp-js-wrapper.js`).

## Guncelleme

Acilista (ayardan kapatilabilir) ve Ayarlar'daki "Guncellemeleri denetle" ile GitHub'daki son surume
bakar. Yeni surum varsa arka planda indirir; "guncelle" `notix` dosyasini degistirir ve yeniden baslar; eski
dosya yaninda `notix.old` olarak kalir (geri donmek icin adini geri cevir). Kendiliginden kurmaz.
Pencere acmadan: `notix --update`. Sistemdeki `curl` ve `tar` kullanilir.

## MCP ayari (Claude Desktop / Claude Code)

`NOTIX_DIR` not klasorudur; verilmezse `Belgeler/Notix`.

```json
{
  "mcpServers": {
    "notix": {
      "command": "C:\\yol\\notix.exe",
      "args": ["--mcp"],
      "env": { "NOTIX_DIR": "C:\\Users\\ben\\Documents\\Notix" }
    }
  }
}
```

Claude Code: `claude mcp add notix -e NOTIX_DIR=/yol/notes -- /yol/notix --mcp`

Yedek gecikmesi `NOTIX_BACKUP_MS` (varsayilan 20000).
