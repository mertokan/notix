// Electron surumunun kendini guncellemesi: release dosyasini indirir, ozetini dogrular, kurar.
// Adres API cevabindan alinmaz: sabit depo adresi + dogrulanmis surumle kurulur (Rust'ta update.rs).
// shortcut: macOS yok (imzasiz .app yerinde degistirilemiyor), orada indirme sayfasi acilir; imzali derleme gelince eklenir.
const fs = require('node:fs')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { Readable } = require('node:stream')
const { pipeline } = require('node:stream/promises')
const { spawn } = require('node:child_process')

const BASE = 'https://github.com/mertokan/notix/releases/download'

// Bu platformun dosyasi ve electron-builder'in ozet listesi; null = kendi kendine kurulamaz.
function asset(v, platform = process.platform, appImage = process.env.APPIMAGE) {
  if (process.arch !== 'x64' || !/^\d{1,5}\.\d{1,5}\.\d{1,5}$/.test(v)) return null
  if (platform === 'win32') return { file: `Notix-Setup-${v}.exe`, yml: 'latest.yml' }
  if (platform === 'linux' && appImage) return { file: `Notix-${v}.AppImage`, yml: 'latest-linux.yml' }
  return null
}

async function sha512(file) {
  const h = createHash('sha512')
  await pipeline(fs.createReadStream(file), h)
  return h.digest('base64')
}

async function indir(v, dir, { base = BASE, a = asset(v) } = {}) {
  if (!a) throw new Error('bu platform icin guncelleme yok')
  const get = async (name, ms) => {
    const r = await fetch(`${base}/v${v}/${name}`, { signal: AbortSignal.timeout(ms) })
    if (!r.ok) throw new Error(`indirilemedi ${r.status}`)
    return r
  }
  const yml = await (await get(a.yml, 15e3)).text()
  const ozet = yml.match(/^sha512: (\S+)/m)?.[1]
  if (!ozet || yml.match(/^path: (.+?)\s*$/m)?.[1] !== a.file) throw new Error('surum bilgisi gecersiz')
  const hedef = path.join(dir, a.file)
  if (fs.existsSync(hedef) && await sha512(hedef) === ozet) return hedef // onceden inmis
  fs.rmSync(dir, { recursive: true, force: true }) // eski surumlerin kurulumu birikmesin
  fs.mkdirSync(dir, { recursive: true })
  const part = hedef + '.part'
  await pipeline(Readable.fromWeb((await get(a.file, 30 * 6e4)).body), fs.createWriteStream(part))
  if (await sha512(part) !== ozet) { fs.rmSync(part, { force: true }); throw new Error('ozet tutmuyor') }
  fs.renameSync(part, hedef)
  return hedef
}

// Arka plandaki indirme ile dugmeye basis ayni indirmeyi bekler.
let suren = null
const download = (v, dir, o) => (suren ||= indir(v, dir, o).finally(() => { suren = null }))

// Kurar; cagiran ardindan uygulamadan cikar. Windows: kurulum sessiz calisir ve Notix'i yeniden acar.
async function install(file, app) {
  if (process.platform === 'win32') {
    const p = spawn(file, ['--updated', '/S', '--force-run'], { detached: true, stdio: 'ignore' })
    await new Promise((ok, no) => p.once('spawn', ok).once('error', no))
    return p.unref()
  }
  const hedef = process.env.APPIMAGE
  const yeni = hedef + '.new' // ayni klasor: yer degistirme tek rename
  fs.copyFileSync(file, yeni)
  fs.chmodSync(yeni, 0o755)
  fs.renameSync(yeni, hedef)
  app.relaunch({ execPath: hedef, args: [] })
}

module.exports = { asset, download, install }
