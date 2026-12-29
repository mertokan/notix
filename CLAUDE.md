# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## İki farklı iş

Bu repo hem bir uygulama hem bir veri deposu. Hangi işi yaptığını ayırt et:

1. **Notları kullanmak/güncellemek** (asıl amaç) — `notes/*.md` dosyalarını doğrudan
   oku/düzenle. Kurallar: @AGENTS.md. Kodu çalıştırmana gerek yok.
2. **Notix'i geliştirmek** — aşağısı.

`notes/` kullanıcının verisidir. Formatını değiştirme, yeniden biçimlendirme,
"düzeltme". `notes/.trash/`, `.notix-token` ve `.notix-config.json` git dışıdır.

## Komutlar

```bash
npm start                                  # masaüstü uygulaması (Electron; server'ı kendi başlatır)
npm run server                             # sadece HTTP sunucu, 127.0.0.1:4321
npm test                                   # tüm testler (node:test, framework yok)
npm run dist                               # bu platformun kurulum dosyası (electron-builder) → dist/
node --test --test-name-pattern="409"      # tek test
```

Electron 43'te binary indirme postinstall'dan ayrıldı: `node_modules/electron/dist`
boşsa `npx install-electron --no` çalıştır.

**Claude Code içinden Electron başlatırken:** ortamda `ELECTRON_RUN_AS_NODE=1`
miras kalıyor, bu haldeyken `require('electron')` API yerine yol string'i döner ve
`app.whenReady` undefined patlar. `env -u ELECTRON_RUN_AS_NODE ./node_modules/electron/dist/electron.exe .`
ile çalıştır.

## Mimari

Kaynak veri **markdown dosyalarıdır**, veritabanı veya JSON değil. Sebebi: AI
ajanları hiçbir entegrasyon olmadan listeyi okuyup işleri işaretleyebilsin.
Bu karar her şeyi belirliyor — bir "gerçek" veri modeli/ORM/şema eklemek amacı bozar.

```
notes/<slug>.md  →  store.js  →  server.js (127.0.0.1)  →  public/ (vanilla JS)
                                      ↑
                                 electron.js (pencere + sunucu aynı process)
```

- **store.js** — tek gerçek mantık. Dosyayı **satır dizisi** olarak tutar; sadece
  hedef satırı değiştirir, tanımadığı satırlara (başlık, serbest metin, girinti,
  boş satır) dokunmaz. Dosyayı komple yeniden üreten bir serializer yazma — elle
  veya AI tarafından yazılmış içerik kaybolur.
- **Optimistic concurrency**: mutasyonlar `expect` alır (istemcinin gördüğü satır
  metni). Uymuyorsa `409` — dosya arada değişmiş demektir (AI veya editör yazmış).
  Bu, çakışan yazımların birbirini ezmesini engelleyen tek mekanizma; kaldırma.
- **Silme yok**: proje silme `notes/.trash/`'e taşır, görev satırı silinir ama
  bitmiş işler `[x]` olarak kalır. Tek gerçek silme `store.purge()` — sadece çöp
  kutusundan, kullanıcı onaylayınca. Geri alma üzerine yazmaz, adı doluysa `slug-2`.
- **server.js** — `node:http`, elle routing, sıfır bağımlılık. `/api/*` token ister,
  gerisi `public/` statik. Sadece `127.0.0.1` dinler; token buna rağmen duruyor
  çünkü localhost portuna tarayıcıdaki herhangi bir sayfa da POST atabilir.
  Kısayollar `.notix-config.json`'da; `PUT /api/config` sadece bilinen alanları
  yazar ve `onConfig` ile electron.js'e haber verir — global kısayol yeniden
  başlatmadan yeniden bağlanır.
- **Otomatik yedek**: `notes/` **kendi** git deposu (`notes/.git`). Her yazımdan
  ~20sn sonra tek commit — geçmiş/geri alma bedava. Üst depoya bulaşmasın diye
  `rev-parse` ile değil `notes/.git` var mı diye bakılır; yoksa `git init`. Git
  yoksa sessizce atlanır, ayarlardan (`backup`) kapatılır. Klasör Notix'in açmadığı
  bir depoysa (`git config notix.backup` işareti yok ve başkasının commit'i var) yedek
  atlanır, ayarlarda uyarı çıkar: `add -A` o deponun her şeyini commit'ler, hook'larını
  çalıştırırdı. İşaretsiz ama yalnız Notix commit'li (eski sürüm) depo kendiliğinden
  işaretlenir (`store.foreignRepo`, Rust'ta `Store::backup_foreign`).
- **Tarih**: satır içinde `@YYYY-MM-DD`, ayrı alan yok — dosya yine düz markdown,
  ajanlar da aynı kuralı yazıyor. `GET /api/due?d=` tarihi gelmiş açık işleri verir
  (`d` istemcinin yerel günü; sunucu UTC'den gün kaydırmasın diye).
- **Satır taşıma**: `PATCH …/tasks/:i` gövdesinde `move` (komşu görevle yer değiştir,
  aradaki metin/başlık yerinde kalır) ya da `to` (başka projeye taşı).
- **Veri taşıma**: `GET /api/export` tüm dosyaları JSON olarak verir, `POST /api/import`
  geri yazar. İçe aktarma üzerine yazmadan önce eskisini `.trash`'e kopyalar —
  "silme yok" kuralı burada da geçerli.
- **Proje belleği**: `## Bellek` bölümü (`GET/PUT /api/projects/:slug/memory`).
  Ayrı dosya değil — ajanlar zaten proje dosyasını okuyor. Bölüm dosyanın
  **sonunda** durur: "sonraki başlığa kadar" kuralı yüzünden ortada olsa altındaki
  başlıksız her şeyi yutardı. `addTask` bu yüzden yeni satırı bölümün üstüne yazar.
  Kapanan ``` bloğunun içindeki `# yorum` başlık sayılmaz (`kodSonu`, Rust'ta `fence_end`).
- **Belge modu**: `GET/PUT /api/projects/:slug/raw` dosyanın tamamını okur/yazar
  (`expect` = açılıştaki içerik, uymazsa 409 ve editör kapanmaz). Satır satır
  eklenemeyen her şey — çok satırlı not, bölüm başlığı, resim, projenin belleği —
  buradan yazılır. Resimler `notes/media/`, `GET /media/<dosya>?t=` ile servis edilir
  (`<img>` başlık gönderemiyor); sadece bilinen uzantılar, 5MB sınırı.
- **public/md.js** — markdown'ın satır içinde gösterimi + yazma kısayolları; iki
  sayfa da (ana pencere, hızlı ekleme) aynı dosyayı `<script>` ile alır. Bağ/resim
  adresleri `http(s)` veya `media/…` değilse düz metin kalır (`javascript:` geçmez).
- **electron.js** — tepside yaşar: pencere `close`'da yok edilmez, gizlenir
  (`window-all-closed` yok) — yoksa pencere kapanınca global hızlı ekleme kısayolu
  da ölüyordu. Çıkış sadece tepsi menüsünden. Tepsi ikonu `public/icon.png`
  (nativeImage svg okumuyor), aynı dosya kurulumun ikonu.
- **electron.js** — tek örnek kilidi (ikinci açılış porta çakışmasın), menü yok
  (Alt gizli menüyü açıp "Çıkış"ı tetikleyebiliyordu), `nativeTheme.themeSource='dark'`.
  Hızlı ekleme kutusundaki proje listesi sayfanın içinde: sistemin açılır menüsü
  pencerenin dışına çiziliyor ve CSS almıyordu. Liste açılınca pencere büyüsün diye
  `POST /api/window` → `onWindow` — ayrı bir IPC/preload yerine zaten aynı process'te
  olan sunucu kullanılıyor.
- **Kurulu sürüm**: `app.isPackaged` ise electron.js `NOTIX_HOME`=userData (token, ayar)
  ve `NOTIX_DIR`=Belgeler/Notix verir; app.asar salt okunur. Ayarlardaki
  `openAtLogin` → `app.setLoginItemSettings` (sadece paketliyken, yoksa electron.exe
  kayda girer). `autoUpdate` → açılışta `GET /api/update` GitHub releases'tan son
  sürümü okur, varsa arka planda indirir (`update.js`; `latest*.yml` sha512 özetiyle doğrular). Düğme
  `POST /api/update` ile kurar: Windows'ta NSIS sessiz kurulum, Linux'ta AppImage yer değişimi. macOS'ta
  (imzasız) ve hata olunca indirme sayfası açılır. Kullanıcı basmadan kurmaz.
- **mcp.js** — dosya erişimi olmayan istemciler için MCP sunucusu: stdio, satır
  ayrımlı JSON-RPC, SDK yok. `store`'u doğrudan çağırır (uygulama kapalıyken de
  çalışır); `expect` zorunlu, silme aracı yok. İstemciye yapıştırılacak ayarı
  `GET /api/info` → `mcp` verir (kurulu sürümde Notix.exe + `ELECTRON_RUN_AS_NODE`).
- **Anlık tazeleme**: `start()` not klasörünü `fs.watch` ile izler, `GET /api/events`
  (SSE, token `?t=`) `<slug>.md` değişince `{"slug"}` yollar. 5sn poll yedek olarak kalır.
- **Görünüm**: dil/tema/vurgu `.notix-config.json`'da (`lang`, `theme`, `accent`;
  izinli değerler server.js `CHOICES`). Çeviriler `public/i18n.js`, temalar
  `style.css`'te `html[data-theme]`/`[data-accent]`. Yeni metin = sözlüğe anahtar (9 dil
  birden); sayılı metin `{one, other…}` biçiminde (`Intl.PluralRules`). Sunucu hata
  metinleri sabit Türkçe ascii kalır — istemci `I18N.te()` ile çevirir, metni
  değiştirirsen `err` sözlüğünü de güncelle. İlk açılış rehberi `rehber()`
  (`localStorage.notixGuide`).
- **Not klasörü seçimi**: config `dir`; electron.js server'ı require etmeden önce
  okuyup `NOTIX_DIR` yapar. `POST /api/pick` → `onPick` → seçince yeniden başlar.
- **Bildirim**: electron.js saatte bir `store.due`, gün başına bir kez (`notify`).
- **Release**: `.github/workflows/release.yml` — `v*` tag'inde Win/Mac/Linux derler,
  GitHub release'e yükler. İmza secret'ları yoksa imzasız.
- **public/** — vanilla JS + DOM API, **build adımı yok**. Framework/bundler ekleme.
  Kullanıcı metni her zaman `textContent` ile basılır (`el()` helper), `innerHTML`
  ile değil — içeriği AI de yazıyor. 5 saniyede bir poll ile tazelenir (input
  odaktayken atlanır), böylece dosyayı dışarıdan değiştiren AI ekranda görünür.

## Rust sürümü (`rust/`)

İkinci, bağımsız indirilen sürüm: aynı not klasörü ve aynı kurallar, arayüz egui. `rust/core`
`store.js`'in birebir karşılığı — **store.js'te davranış değiştirirsen core'u da değiştir**;
`cargo test` JS ile çıktıyı karşılaştırır (`tests/equiv.rs`) ve `mcp.test.js`'i Rust'a karşı
koşar. Sürüm numarası `package.json` ile `rust/Cargo.toml`'da aynı tutulur (MCP `serverInfo`
karşılaştırılıyor). HTTP API yok (Electron'da arayüzle sunucu arasındaki köprüydü); ajanlar
`notix --mcp` kullanır. Arayüzü doğrulama: `NOTIX_DIR=<geçici> NOTIX_HOME=<geçici> notix --shot <klasör> [--selftest]`
(ikisi verilmezse çalışmaz: selftest not klasöründeki `notix.md`'yi yazar).
Güncelleme (`update.rs`): denetim `server.js`'tekiyle aynı adresi sorar; ayarlardaki "güncelle"
(ya da `notix --update`) release dosyasını indirip çalışan exe'nin yerine koyar, eskisi `notix.old`
kalır, sonra yeniden başlar. `autoUpdate` açıksa yeni sürüm arka planda
`.notix-update/`'e iner; kendiliğinden kurmaz. HTTP/arşiv crate'i yok: işletim sisteminin
`curl` ve `tar`'ı çağrılır; indirme adresi API cevabından değil sabit release adresinden kurulur
(`--shot` altında ağa çıkılmaz).
Release: `v*` etiketi Electron ve Rust derlemelerini aynı taslak release'e yükler.

## Bağımlılıklar

Electron tarafında runtime bağımlılığı **sıfır** (hepsi node stdlib), tek devDependency `electron`. Rust tarafı crate kullanır (egui, tray-icon, global-hotkey…), yine de az tut.
Bu kasıtlı. Paket eklemek bir karar — birkaç satırla çözülen şey için ekleme.
Eklenecekse en güncel sürüm (`npm view <pkg> version`).

## Kapsam dışı bırakılanlar

- **Mobil / PWA / LAN erişimi**: hesap-bulut olmadan ev dışından erişilemediği için
  kaldırıldı. Geri gelirse sunucu bind'ı `0.0.0.0` + manifest, ya da gerçek senkron.
