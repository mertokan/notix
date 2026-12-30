// node --test
const test = require('node:test')
const assert = require('node:assert')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')

process.env.NOTIX_DIR = fs.mkdtempSync(path.join(os.tmpdir(), 'notix-'))
const store = require('./store')

test('yazilan her sey korunur, sadece hedef satir degisir', () => {
  const slug = store.create('Servix Web')
  assert.equal(slug, 'servix-web')

  fs.writeFileSync(path.join(store.DIR, 'servix-web.md'), [
    '# Servix Web',
    '',
    'AI notu: burasi elle yazilmis serbest metin, silinmemeli.',
    '- [ ] gateway timeout ayarla',
    '  - [x] alt gorev',
    '',
  ].join('\n'))

  const p = store.parse(slug)
  assert.equal(p.title, 'Servix Web')
  assert.deepEqual(p.items.filter((x) => x.kind === 'task').map((x) => [x.i, x.done, x.text]), [
    [3, false, 'gateway timeout ayarla'],
    [4, true, 'alt gorev'],
  ])

  store.updateTask(slug, 3, { expect: 'gateway timeout ayarla', done: true })
  store.addTask(slug, 'yeni gorev')
  const after = fs.readFileSync(path.join(store.DIR, 'servix-web.md'), 'utf8')
  assert.match(after, /AI notu: burasi elle yazilmis serbest metin, silinmemeli\./)
  assert.match(after, /- \[x\] gateway timeout ayarla/)
  assert.match(after, /^ {2}- \[x\] alt gorev$/m) // girinti korunur
  assert.match(after, /- \[ \] yeni gorev/)
})

test('arada degisen satiri ezmez (409)', () => {
  const slug = store.create('Yaris')
  store.addTask(slug, 'ilk')
  const i = store.parse(slug).items.find((x) => x.kind === 'task').i
  store.updateTask(slug, i, { text: 'AI bunu degistirdi' }) // baskasi yazdi
  assert.throws(() => store.updateTask(slug, i, { expect: 'ilk', done: true }), { code: 409 })
})

test('hizli ekleme: Inbox ikinci kez olusturulunca sifirlanmaz', () => {
  const slug = store.create('Inbox') // kutu her acilista create cagiriyor
  store.addTask(slug, 'ilk fikir')
  assert.equal(store.create('Inbox'), slug)
  store.addTask(slug, 'ikinci fikir')
  assert.deepEqual(
    store.parse(slug).items.filter((x) => x.kind === 'task').map((x) => x.text),
    ['ilk fikir', 'ikinci fikir'])
})

test('turkce harfler slugda kaybolmaz', () => {
  assert.equal(store.create('Ev İşleri'), 'ev-isleri')
  assert.equal(store.slugify('Çöp Güncesi ıI'), 'cop-guncesi-ii')
})

test('slug disari cikamaz', () => {
  assert.throws(() => store.parse('../../etc/passwd'), { code: 400 })
})

test('ad degistirme: sadece baslik satiri ve dosya adi degisir', () => {
  const slug = store.create('Eski Ad')
  store.addTask(slug, 'duran is')
  fs.appendFileSync(path.join(store.DIR, slug + '.md'), 'elle yazilmis not\n')

  const next = store.rename(slug, 'Yeni Ad')
  assert.equal(next, 'yeni-ad')
  const after = fs.readFileSync(path.join(store.DIR, 'yeni-ad.md'), 'utf8')
  assert.match(after, /^# Yeni Ad$/m)
  assert.match(after, /- \[ \] duran is/)
  assert.match(after, /elle yazilmis not/)
  assert.equal(fs.existsSync(path.join(store.DIR, 'eski-ad.md')), false)

  store.create('Cakisan')
  assert.throws(() => store.rename('yeni-ad', 'Cakisan'), { code: 409 })
})

test('alt gorev girintili, serbest not isaretsiz eklenir', () => {
  const slug = store.create('Satir Turleri')
  store.addTask(slug, 'ana is')
  store.addTask(slug, 'alt is', 'sub')
  store.addTask(slug, 'sadece not', 'note')
  const items = store.parse(slug).items.filter((x) => x.kind !== 'heading' && x.text.trim())
  assert.deepEqual(items.map((x) => [x.kind, x.text]), [['task', 'ana is'], ['task', 'alt is'], ['text', 'sadece not']])
  assert.match(fs.readFileSync(path.join(store.DIR, slug + '.md'), 'utf8'), /^ {2}- \[ \] alt is$/m)
})

test('arama tum projelerde, buyuk/kucuk harf farketmez', () => {
  store.importFile('arama-1', '# Arama 1\n- [ ] Kritik Kayit\n')
  store.importFile('arama-2', '# Arama 2\n- [x] kritik olmayan\n')
  const hits = store.search('KRITIK')
  assert.deepEqual(hits.map((h) => h.slug).sort(), ['arama-1', 'arama-2'])
  assert.equal(hits.find((h) => h.slug === 'arama-2').done, true)
  assert.equal(store.search('k').length, 0) // tek harf aranmaz
})

test('ice aktarma eskisini ezmeden once .trash e kopyalar', () => {
  store.importFile('tasinan', '# Tasinan\n- [ ] ilk surum\n')
  const r = store.importFile('tasinan', '# Tasinan\n- [ ] ikinci surum\n')
  assert.equal(r.replaced, true)
  assert.match(fs.readFileSync(path.join(store.DIR, 'tasinan.md'), 'utf8'), /ikinci surum/)
  const yedek = fs.readdirSync(path.join(store.DIR, '.trash')).filter((f) => f.startsWith('tasinan-'))
  assert.equal(yedek.length, 1)
  assert.match(fs.readFileSync(path.join(store.DIR, '.trash', yedek[0]), 'utf8'), /ilk surum/)
  assert.equal(store.exportAll()['tasinan'], '# Tasinan\n- [ ] ikinci surum\n')
  // disaridan gelen ad temizlenir: klasor disina cikamaz, hicbir gecerli harf yoksa reddedilir
  assert.equal(store.importFile('../kacak', 'x').slug, 'kacak')
  assert.throws(() => store.importFile('../..', 'x'), { code: 400 })
})

test('bellek: bolum yoksa acilir, varsa sadece o araliga dokunur', () => {
  const slug = store.create('Bellekli')
  store.addTask(slug, 'duran is')
  fs.appendFileSync(path.join(store.DIR, slug + '.md'), '## Notlar\n\nelle yazilmis\n')

  store.setMemory(slug, 'Prod veritabani `x`.\nKarar: auth NextAuth.')
  const m = store.memory(slug)
  assert.match(m.text, /Prod veritabani/)
  const dosya = fs.readFileSync(path.join(store.DIR, slug + '.md'), 'utf8')
  assert.match(dosya, /^# Bellekli\n/)          // baslik yerinde
  assert.match(dosya, /## Bellek/)
  assert.match(dosya, /- \[ \] duran is/)        // isler duruyor
  assert.match(dosya, /## Notlar[\s\S]*elle yazilmis/) // diger bolum bozulmadi

  // bellek en altta: yeni is onun ustune girer, bellege karismaz
  store.addTask(slug, 'sonradan eklenen is')
  assert.equal(store.memory(slug).text.includes('sonradan eklenen is'), false)
  assert.equal(store.parse(slug).items.some((x) => x.kind === 'task' && x.text === 'sonradan eklenen is'), true)

  store.setMemory(slug, 'Tek satir', store.memory(slug).text) // guncelleme
  assert.equal(store.memory(slug).text, 'Tek satir')
  assert.match(fs.readFileSync(path.join(store.DIR, slug + '.md'), 'utf8'), /## Notlar/)

  assert.throws(() => store.setMemory(slug, 'baska', 'eski hali'), { code: 409 })

  store.setMemory(slug, '', 'Tek satir')         // bosaltinca bolum kalkar
  assert.equal(store.memory(slug).from, -1)
  assert.doesNotMatch(fs.readFileSync(path.join(store.DIR, slug + '.md'), 'utf8'), /## Bellek/)
})

test('belge modu: tum dosya yazilir, arada degistiyse 409', () => {
  const slug = store.create('Bellek')
  store.addTask(slug, 'ilk is')
  const eski = store.read(slug)

  store.write(slug, '# Bellek\n\nUzun not.\n\n![ekran](media/a-1.png)\n\n## Kararlar\n\n- [ ] ilk is\n', eski)
  const p = store.parse(slug)
  assert.equal(p.items.find((x) => x.kind === 'heading' && x.level === 2).text, 'Kararlar')
  assert.equal(p.items.some((x) => x.text === 'Uzun not.'), true)
  assert.equal(p.items.filter((x) => x.kind === 'task').length, 1)

  // arada baskasi yazdi: eski icerikle kaydetmeye calisinca 409
  assert.throws(() => store.write(slug, '# Bellek\n', eski), { code: 409 })
})

test('resim: sadece bilinen uzanti, klasor disina cikamaz', () => {
  const yol = store.saveMedia('Ekran Görüntüsü.png', Buffer.from('deneme').toString('base64'))
  assert.match(yol, /^media\/ekran-goruntusu-\d+\.png$/)
  assert.equal(fs.readFileSync(path.join(store.DIR, yol), 'utf8'), 'deneme')
  assert.equal(store.mediaFile(yol.slice(6)).type, 'image/png')
  assert.throws(() => store.saveMedia('kotu.exe', 'AA=='), { code: 400 })
  assert.throws(() => store.mediaFile('../../store.js'), { code: 400 })
})

test('cop kutusu: geri alma, ad cakismasi ve kalici silme', () => {
  const slug = store.create('Copluk')
  store.addTask(slug, 'geri gelecek is')
  store.remove(slug)

  const bin = store.trash().filter((b) => b.file.startsWith('copluk-'))
  assert.equal(bin.length, 1)
  assert.equal(bin[0].title, 'Copluk')
  assert.equal(bin[0].open, 1)

  assert.equal(store.restore(bin[0].file), 'copluk') // eski adina doner
  assert.match(fs.readFileSync(path.join(store.DIR, 'copluk.md'), 'utf8'), /geri gelecek is/)
  assert.equal(store.trash().some((b) => b.file === bin[0].file), false)

  store.remove('copluk')
  store.create('Copluk') // ad bosalinca yenisi acildi
  const yine = store.trash().find((b) => b.file.startsWith('copluk-'))
  assert.equal(store.restore(yine.file), 'copluk-2') // ustune yazmaz

  store.remove('copluk-2')
  const silinecek = store.trash().find((b) => b.file.startsWith('copluk-2-'))
  store.purge(silinecek.file)
  assert.equal(fs.existsSync(path.join(store.DIR, '.trash', silinecek.file)), false)
  assert.throws(() => store.purge('../../store.js'), { code: 400 })
})

test('proje silme = .trash e tasima', () => {
  const slug = store.create('Gecici')
  store.remove(slug)
  assert.equal(store.list().some((p) => p.slug === slug), false)
  assert.equal(fs.readdirSync(path.join(store.DIR, '.trash')).filter((f) => f.startsWith(slug + '-')).length, 1)
})

test('guncelleme indirme: ozet tutmazsa dosya birakmaz, tutarsa bir kez iner; surum yol tasiyamaz', async () => {
  const { asset, download } = require('./update')
  for (const v of ['../../x', '1.2.3/..', '1.2.3?x', '1.2', '']) assert.equal(asset(v, 'win32'), null)
  assert.equal(asset('1.2.3', 'darwin'), null)
  const govde = Buffer.from('kurulum'), a = { file: 'Notix-Setup-1.2.3.exe', yml: 'latest.yml' }
  let ozet = 'yanlis', indirme = 0
  const srv = require('node:http').createServer((q, r) => {
    if (q.url.endsWith('.yml')) return r.end(`version: 1.2.3\npath: ${a.file}\nsha512: ${ozet}\n`)
    indirme++
    r.end(govde)
  })
  await new Promise((ok) => srv.listen(0, '127.0.0.1', ok))
  const dir = path.join(store.DIR, '..', path.basename(store.DIR) + '-indir'), o = { base: `http://127.0.0.1:${srv.address().port}`, a }
  try {
    await assert.rejects(download('1.2.3', dir, o), /ozet/)
    assert.deepEqual(fs.readdirSync(dir), [])
    ozet = require('node:crypto').createHash('sha512').update(govde).digest('base64')
    const [f] = await Promise.all([download('1.2.3', dir, o), download('1.2.3', dir, o)])
    await download('1.2.3', dir, o)
    assert.equal(fs.readFileSync(f, 'utf8'), 'kurulum')
    assert.equal(indirme, 2)
  } finally { srv.closeAllConnections(); srv.close(); fs.rmSync(dir, { recursive: true, force: true }) }
})

test('not ve baslik satiri duzenlenir/silinir; expect tutmazsa dokunulmaz', () => {
  const slug = store.create('Not satiri')
  store.addTask(slug, 'ilk not', 'note')
  const it = store.parse(slug).items.find((x) => x.text === 'ilk not')
  assert.throws(() => store.updateTask(slug, it.i, { remove: true }), { code: 409 })
  assert.throws(() => store.updateTask(slug, it.i, { expect: 'baska', remove: true }), { code: 409 })
  store.updateTask(slug, it.i, { expect: 'ilk not', text: 'yeni not' })
  assert.equal(store.parse(slug).items[it.i].text, 'yeni not')
  store.updateTask(slug, it.i, { expect: 'yeni not', remove: true })
  assert.ok(!store.parse(slug).items.some((x) => x.text === 'yeni not'))
})

test('surum karsilastirma: sadece daha yeni olan guncelleme sayilir', () => {
  process.env.NOTIX_HOME = store.DIR // token/ayar repo'ya degil gecici dizine yazilsin
  const { newer } = require('./server')
  assert.equal(newer('0.2.0', '0.1.0'), true)
  assert.equal(newer('0.1.0', '0.1.0'), false)
  assert.equal(newer('0.1.10', '0.1.9'), true)
  assert.equal(newer('1.0', '0.9.9'), true)
  assert.equal(newer('0.0.9', '0.1.0'), false)
  assert.equal(newer('0.4.2', '0.4.3-beta.1'), false) // beta kullanana eski kararli surum onerilmez
  assert.equal(newer('0.4.3', '0.4.3-beta.1'), true)
})

test('cok satirli yapistirma oldugu gibi girer, girinti korunur', () => {
  const slug = store.create('Yapistirma')
  store.addTask(slug, 'Sunucu kurulumu\n  - [ ] paketleri kur\n  - dns kaydi\n\nnot: staging once')
  const lines = fs.readFileSync(path.join(store.DIR, 'yapistirma.md'), 'utf8').split('\n')
  assert.deepEqual(lines.slice(lines.indexOf('- [ ] Sunucu kurulumu'), lines.indexOf('- [ ] Sunucu kurulumu') + 5), [
    '- [ ] Sunucu kurulumu',
    '  - [ ] paketleri kur',
    '  - dns kaydi',
    '',
    'not: staging once',
  ])
  const items = store.parse(slug).items
  assert.equal(items.find((x) => x.text === 'paketleri kur').indent, 2)
  assert.equal(items.find((x) => x.text === '- dns kaydi').indent, 2)
})

test('satir tasima: komsu gorevle yer degistirir, arasi bozulmaz', () => {
  const slug = store.create('Sira')
  fs.writeFileSync(path.join(store.DIR, 'sira.md'), [
    '# Sira',
    '- [ ] birinci',
    'serbest metin',
    '- [ ] ikinci',
    '',
  ].join('\n'))
  store.moveTask(slug, 3, 'up', 'ikinci')
  assert.deepEqual(fs.readFileSync(path.join(store.DIR, 'sira.md'), 'utf8').split('\n').slice(1, 4),
    ['- [ ] ikinci', 'serbest metin', '- [ ] birinci'])
  store.moveTask(slug, 1, 'up', 'ikinci') // liste basi: sessizce durur
  assert.equal(store.parse(slug).items[1].text, 'ikinci')
  assert.throws(() => store.moveTask(slug, 1, 'down', 'baska metin'), /satir degismis/)
})

test('baska projeye tasima: kaynaktan gider, hedefe girer', () => {
  const a = store.create('Kaynak')
  const b = store.create('Hedef')
  store.addTask(a, 'tasinacak is', 'sub')
  store.moveToProject(a, store.parse(a).items.find((x) => x.text === 'tasinacak is').i, b, 'tasinacak is')
  assert.equal(store.parse(a).items.filter((x) => x.kind === 'task').length, 0)
  assert.deepEqual(store.parse(b).items.filter((x) => x.kind === 'task').map((x) => [x.text, x.indent]), [['tasinacak is', 0]])
  assert.throws(() => store.moveToProject(b, 1, 'olmayan-proje', 'tasinacak is'), /hedef proje yok/)
})

test('utf-8 olmayan dosya okunur ama degistirilmez; tasima satiri kaybetmez', () => {
  const a = store.create('Utf Kaynak')
  const b = store.create('Bozuk')
  store.addTask(a, 'tasinacak is')
  // Windows-1254 ile kaydedilmis dosya: 0xFE ('ş') utf-8 degil
  const bozuk = Buffer.from('# Bozuk\n\n- [ ] i\xFE\n', 'latin1')
  fs.writeFileSync(path.join(store.DIR, 'bozuk.md'), bozuk)
  assert.equal(store.parse(b).items.filter((x) => x.kind === 'task').length, 1)
  assert.throws(() => store.updateTask(b, 2, { done: true }), /gecersiz dosya/)
  assert.throws(() => store.addTask(b, 'yeni'), /gecersiz dosya/)
  assert.throws(() => store.write(b, 'x', 'y'), /gecersiz dosya/)
  const i = store.parse(a).items.find((x) => x.kind === 'task').i
  assert.throws(() => store.moveToProject(a, i, b, 'tasinacak is'), /gecersiz dosya/)
  assert.equal(store.parse(a).items.filter((x) => x.kind === 'task').length, 1)
  assert.deepEqual(fs.readFileSync(path.join(store.DIR, 'bozuk.md')), bozuk)
})

test('bugun: tarihi gelmis acik isler, gelecektekiler haric', () => {
  const slug = store.create('Tarihli')
  store.addTask(slug, 'gecmis is @2020-01-01')
  store.addTask(slug, 'bugunku is @2026-09-11')
  store.addTask(slug, 'ileri is @2099-01-01')
  store.addTask(slug, 'tarihsiz is')
  const bitmis = store.parse(slug).items.find((x) => x.text.startsWith('gecmis'))
  const due = store.due('2026-09-11')
  assert.deepEqual(due.map((x) => x.date), ['2020-01-01', '2026-09-11'])
  store.updateTask(slug, bitmis.i, { expect: bitmis.text, done: true })
  assert.deepEqual(store.due('2026-09-11').map((x) => x.date), ['2026-09-11']) // bitmisler dusuyor
})

test('dosya degisince /api/events slug ile haber verir, tokensiz 401', async () => {
  process.env.NOTIX_HOME = store.DIR
  const { start, TOKEN } = require('./server')
  const server = start(0) // rastgele port
  await new Promise((r) => server.once('listening', r))
  const base = `http://127.0.0.1:${server.address().port}/api/events`
  try {
    assert.equal((await fetch(base)).status, 401)
    const ac = new AbortController()
    const res = await fetch(`${base}?t=${TOKEN}`, { signal: ac.signal })
    assert.equal(res.headers.get('content-type'), 'text/event-stream')
    const reader = res.body.getReader()
    await reader.read() // ilk ": ok" = abone olundu
    fs.writeFileSync(path.join(store.DIR, 'olay-testi.md'), '# Olay\n')
    fs.writeFileSync(path.join(store.DIR, 'yok-sayilir.tmp'), 'x')
    // macOS FSEvents onceki testlerin yazimlarini da gec bildirebiliyor; bizimkini bekle.
    let got = ''
    while (!got.includes('data: {"slug":"olay-testi"}\n\n')) got += new TextDecoder().decode((await reader.read()).value)
    assert.doesNotMatch(got, /yok-sayilir/)
    ac.abort()
  } finally {
    server.closeAllConnections()
    await new Promise((r) => server.close(r))
  }
})

test('bellek basligi: yoksa verilen dilde acilir, varsa dosyadaki korunur', () => {
  const slug = store.create('Baslik dili')
  store.setMemory(slug, 'ilk', null, 'Memory')
  assert.match(store.read(slug), /^## Memory$/m)
  store.setMemory(slug, 'ikinci', 'ilk') // varsayilan Bellek ama mevcut baslik degismez
  assert.match(store.read(slug), /^## Memory$/m)
  assert.doesNotMatch(store.read(slug), /Bellek/)
})

test('mcp: ayarda yedek kapaliysa ajan yazimi git deposu acmaz', async (t) => {
  const { spawn, spawnSync } = require('node:child_process')
  if (spawnSync('git', ['--version']).status !== 0) return t.skip('git yok')
  const yaz = (backup) => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'notix-yedek-'))
    const home = fs.mkdtempSync(path.join(os.tmpdir(), 'notix-yedek-home-'))
    fs.writeFileSync(path.join(home, '.notix-config.json'), JSON.stringify({ backup }))
    const p = spawn(process.execPath, [path.join(__dirname, 'mcp.js')], {
      env: { ...process.env, NOTIX_DIR: dir, NOTIX_HOME: home, NOTIX_BACKUP_MS: '50' }, stdio: ['pipe', 'ignore', 'inherit'],
    })
    t.after(() => p.kill()) // stdin acik kalir: yedek zamanlayicisi unref, process erken cikarsa test bos gecerdi
    p.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'add_task', arguments: { slug: 'ev', text: 'x', create: true } } }) + '\n')
    return dir
  }
  const depo = (d) => fs.existsSync(path.join(d, '.git'))
  const bekle = (ms) => new Promise((r) => setTimeout(r, ms))
  const acik = yaz(true), kapali = yaz(false)
  for (let i = 0; i < 150 && !depo(acik); i++) await bekle(100)
  assert.ok(depo(acik), 'yedek acikken depo acilmali')
  await bekle(500)
  assert.ok(fs.existsSync(path.join(kapali, 'ev.md')), 'yazim yapilmis olmali')
  assert.ok(!depo(kapali))
})

test('yedek: baskasinin git deposuna commit atilmaz, eski Notix deposu surer', async (t) => {
  const { spawn, spawnSync } = require('node:child_process')
  if (spawnSync('git', ['--version']).status !== 0) return t.skip('git yok')
  const git = (d, ...a) => spawnSync('git', ['-C', d, ...a], { encoding: 'utf8' })
  const say = (d) => git(d, 'log', '--oneline').stdout.trim().split('\n').length
  const depo = (email) => { // icinde tek commit olan depo, sonra mcp.js oraya bir satir yazar
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'notix-depo-'))
    fs.writeFileSync(path.join(dir, 'eski.md'), '# Eski\n')
    git(dir, 'init', '-q'); git(dir, 'add', '-A')
    assert.equal(git(dir, '-c', 'user.name=x', '-c', 'user.email=' + email, '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'ilk').status, 0)
    const p = spawn(process.execPath, [path.join(__dirname, 'mcp.js')], {
      env: { ...process.env, NOTIX_DIR: dir, NOTIX_HOME: dir, NOTIX_BACKUP_MS: '50' }, stdio: ['pipe', 'ignore', 'inherit'],
    })
    t.after(() => p.kill())
    p.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'add_task', arguments: { slug: 'ev', text: 'x', create: true } } }) + '\n')
    return dir
  }
  const bekle = (ms) => new Promise((r) => setTimeout(r, ms))
  const yabanci = depo('biri@ornek.com'), eski = depo('notix@local')
  for (let i = 0; i < 150 && say(eski) < 2; i++) await bekle(100)
  assert.equal(say(eski), 2, 'yalniz Notix commit\'li depo benimsenir')
  assert.equal(git(eski, 'config', '--local', '--get', 'notix.backup').stdout.trim(), 'true')
  await bekle(500)
  assert.ok(fs.existsSync(path.join(yabanci, 'ev.md')), 'yazim yapilmis olmali')
  assert.equal(say(yabanci), 1)
})

test('bellek: kod blogundaki "# yorum" bolumu bitirmez, kapanmayan blok sayilmaz', () => {
  const slug = store.create('Kodlu Bellek')
  const f = path.join(store.DIR, slug + '.md')
  fs.writeFileSync(f, '# K\n\n## Bellek\n\n```bash\n# yorum\nls\n```\nson\n\n## Diger\nx\n')
  assert.equal(store.memory(slug).text, '```bash\n# yorum\nls\n```\nson')
  fs.writeFileSync(f, '# K\n\n## Bellek\n\n```bash\nls\n\n## Diger\nx\n')
  assert.equal(store.memory(slug).text, '```bash\nls')
})

test('not klasorunde gecersiz adli .md (README.md) listeyi dusurmez', () => {
  fs.writeFileSync(path.join(store.DIR, 'README.md'), '# elle')
  assert.ok(Array.isArray(store.list()))
  fs.unlinkSync(path.join(store.DIR, 'README.md'))
})
