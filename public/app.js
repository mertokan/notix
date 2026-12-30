const q = new URLSearchParams(location.search)
if (q.get('t')) { localStorage.notixToken = q.get('t'); history.replaceState(null, '', location.pathname + location.hash) }
MD.setToken(localStorage.notixToken || '')

const api = async (p, o = {}) => {
  // fetch reddi = ag hatasi; sunucunun sabit hata metni secili dile cevrilir
  const r = await fetch('/api' + p, { ...o, headers: { 'content-type': 'application/json', 'x-notix-token': localStorage.notixToken || '' } })
    .catch((e) => { throw new Error(I18N.te(e.message)) })
  const b = await r.json().catch(() => ({}))
  if (!r.ok) throw Object.assign(new Error(I18N.te(b.error || r.status)), { status: r.status, raw: b.error })
  return b
}

function el(tag, props, ...kids) {
  const n = Object.assign(document.createElement(tag), props)
  for (const k of kids.flat()) if (k != null) n.append(k)
  return n
}
const $ = (id) => document.getElementById(id)

// Yazma kutulari textarea: uzun satir tek satira sikisip okunmaz olmasin, saran
// metin icinde istedigin yeri secip kopyalayabil. Enter yine kaydeder/gonderir,
// Shift+Enter alt satir acar (cok satirli yapistirma da boyle korunur).
const buyut = (ta) => { ta.style.height = '0'; ta.style.height = ta.scrollHeight + 'px' }
function kutu(props, enter) {
  const ta = el('textarea', { rows: 1, spellcheck: false, ...props })
  ta.addEventListener('input', () => buyut(ta))
  ta.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); enter(ta) } })
  return ta
}

let cur = null
let view = null // proje disi ekran (bugun, cop kutusu): dil degisince yeniden cizilir
let hi = null // aramadan gelince vurgulanacak satir
let toastT
function say(msg) {
  const n = $('toast')
  n.textContent = msg
  n.classList.add('on')
  clearTimeout(toastT)
  toastT = setTimeout(() => n.classList.remove('on'), 3200)
}
// 409'larin cogu "arada degismis"; ad cakismasi da 409 ama tazelemek cozmez.
const oops = (e) => { say(e.status === 409 && e.raw !== 'bu isimde proje var' ? t('changedRefreshed') : t('failed', { e: e.message })); open_(cur) }

// Yerel gun: sunucunun degil kullanicinin takvimi esas (toISOString UTC verir).
const bugun = (ekle = 0) => { const d = new Date(); d.setDate(d.getDate() + ekle); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10) }

async function loadProjects() {
  const [list, bin, due] = await Promise.all([api('/projects'), api('/trash').catch(() => []), api('/due?d=' + bugun()).catch(() => [])])
  $('today').querySelector('.count').textContent = due.length ? String(due.length) : ''
  $('today').classList.toggle('clear', !due.length)
  $('projects').replaceChildren(...list.map((p) =>
    el('a', { className: 'proj' + (p.slug === cur ? ' on' : '') + (p.open ? '' : ' clear'), href: '#' + p.slug },
      el('span', { className: 'name', textContent: p.title }),
      el('span', { className: 'count', textContent: p.open ? String(p.open) : '' }))))
  $('bin').querySelector('.count').textContent = bin.length ? String(bin.length) : ''
  $('bin').classList.toggle('clear', !bin.length)
}

// Satirin kimligi metnidir (store'un `expect`'i de oyle). Poll ile gelen bir
// degisiklik = dosyayi baskasi yazmis; o satir amber yanar.
let snap = new Map()

let gun = null // ekleme kutusunda secili tarih: 0 bugun, 1 yarin

async function open_(slug, poll) {
  if (!slug || finding() || editing) return
  const ayni = slug === cur
  if (!ayni) { hi = null; gun = null; cur = slug }
  view = null // vurgu sadece gelinen projede kalir
  const [p, mem] = await Promise.all([
    api('/projects/' + slug),
    api(`/projects/${slug}/memory`).catch(() => ({ text: '', from: -1, to: -1 })),
  ])
  const tasks = p.items.filter((x) => x.kind === 'task')
  // ayni metin iki gorevde olabilir: metin -> [acik, bitmis] sayisi; yalniz artan sayi "disaridan degisti" demek
  const now = new Map()
  for (const x of tasks) { const c = now.get(x.text) || [0, 0]; c[+x.done]++; now.set(x.text, c) }
  const hot = new Set(poll ? [...now].filter(([k, c]) => { const o = snap.get(k) || [0, 0]; return c[0] > o[0] || c[1] > o[1] }).map(([k]) => k) : [])
  snap = now
  const open = tasks.filter((x) => !x.done).length
  const taslak = document.querySelector('.add')?.elements // yeniden cizim yazilmakta olani silmesin
  const [metin, tur] = taslak && ayni ? [taslak.text.value, taslak.kind.value] : ['', 'task']
  const title = el('h2', { textContent: p.title, title: t('renameHint'), onclick: () => renameProject(p, title) })

  $('main').replaceChildren(
    el('header', {},
      el('span', { className: 'hash', ariaHidden: 'true', textContent: '#' }),
      title,
      el('span', { className: 'meta', textContent: t('counts', { open: t('qOpen', { n: open }), done: t('nDone', { n: tasks.length - open }) }) }),
      el('button', { className: 'link', textContent: t('doc'), title: t('docHint'), onclick: openDoc }),
      el('button', { className: 'link', textContent: hidden() ? t('showDone') : t('hideDone'), onclick: toggleDone }),
      el('button', { className: 'link warn', textContent: t('toTrash'), title: t('toTrashHint'), onclick: () => trashProject(slug) })),
    bellekPaneli(mem, p.items.find((x) => x.i === mem.from)),
    // bellek bolumunun satirlari listede tekrar gorunmesin
    el('ul', { className: 'tasks' }, p.items
      .filter((it) => !(mem.from >= 0 && it.i >= mem.from && it.i < mem.to))
      .map((it) => row(it, hot.has(it.text), it.i === p.items.find((x) => x.kind === 'heading')?.i))),
    el('form', { className: 'add', onsubmit: addTask },
      el('div', { className: 'yaz' }, ekleKutusu(metin), el('button', { textContent: t('add') })),
      el('div', { className: 'turler', role: 'radiogroup', ariaLabel: t('lineKind') },
        ...[['task', '[ ]', 'kindTask'], ['sub', '↳', 'kindSub'], ['note', '¶', 'kindNote']].map(([v, isaret, ad]) =>
          // fareyle secince yazmaya devam edilsin; klavyede (detail 0) odak turlerde kalir
          el('label', { onclick: (e) => e.detail && requestAnimationFrame(() => document.querySelector('.add textarea').focus()) }, el('input', { type: 'radio', name: 'kind', value: v, checked: v === tur }),
            el('span', { ariaHidden: 'true', textContent: isaret + ' ' }), t(ad))),
        ...['today', 'tomorrow'].map((ad, n) => {
          return el('button', { type: 'button', className: 'gun', ariaPressed: String(gun === n), textContent: t(ad), title: '@' + bugun(n), onclick: () => {
            gun = gun === n ? null : n
            document.querySelectorAll('.gun').forEach((x, i) => { x.ariaPressed = String(gun === i) })
            document.querySelector('.add textarea').focus()
          } })
        }))))
  if (metin) buyut(document.querySelector('.add textarea'))

  if (!poll) $('main').querySelector('.hit')?.scrollIntoView({ block: 'center' })
  if (hot.size) say(t('fileChanged', { n: hot.size }))
  loadProjects()
}

/* --- proje bellegi: dosyadaki "## Bellek" bolumu, ekranin en ustunde --- */
function bellekSatirlari(text) {
  const satirlar = text.split('\n')
  let kod = -1 // icinde olunan kod blogunun son satiri
  return satirlar.map((satir, i) => {
    if (i <= kod) return null
    // store.js kodSonu ile ayni kural: kapanmayan ``` duz satirdir
    const dil = /^\s*```([^`]*)$/.exec(satir)
    const son = dil ? satirlar.findIndex((s, k) => k > i && s.trim() === '```') : -1
    if (son > 0) {
      kod = son
      return el('div', { className: 'kod' }, dil[1].trim() ? el('span', { textContent: dil[1].trim() }) : null,
        el('pre', { textContent: satirlar.slice(i + 1, son).join('\n') }))
    }
    const h = /^(#{1,6}) (.*)$/.exec(satir)
    if (h) return el('p', { className: 'mh' }, MD.render(h[2], true))
    if (!satir.trim()) return null
    const t = /^(\s*)- \[( |x|X)\] ?(.*)$/.exec(satir)
    if (t) return el('p', { className: 'mt' + (t[2] === ' ' ? '' : ' bitti') },
      el('span', { className: 'box', ariaHidden: 'true', textContent: t[2] === ' ' ? '[ ] ' : '[x] ' }), MD.render(t[3], true))
    const m = /^(\s*)- (.*)$/.exec(satir)
    if (!m) return el('p', {}, MD.render(satir, true))
    const li = el('p', { className: 'ml' }, MD.render(m[2], true))
    li.style.setProperty('--ind', Math.min(m[1].replace(/\t/g, '  ').length, 16))
    return li
  }).filter(Boolean)
}

// baslik: dosyadaki gercek bolum basligi satiri (## Bellek, ## Memory…)
const gizliBellek = () => { try { return JSON.parse(localStorage.notixMemHide || '[]') } catch { return [] } }
function bellekPaneli(mem, baslik) {
  const kapali = !!mem.text && gizliBellek().includes(cur)
  const govde = mem.text
    ? el('div', { className: 'mem-body txt' }, bellekSatirlari(mem.text))
    : el('p', { className: 'mem-bos', textContent: t('memEmpty') })

  return el('section', { className: 'mem' + (mem.text ? '' : ' bos') + (kapali ? ' kapali' : '') },
    el('div', { className: 'mem-bar' },
      el('span', { className: 'etiket', textContent: t('memory') }),
      el('span', { className: 'yol', textContent: mem.from >= 0 ? t('memWhere', { h: baslik ? '#'.repeat(baslik.level) + ' ' + baslik.text : '#', n: mem.from + 1 }) : t('memNone') }),
      mem.text ? el('button', { className: 'link', ariaExpanded: String(!kapali), textContent: t(kapali ? 'memShow' : 'memHide'), onclick: () => {
        localStorage.notixMemHide = JSON.stringify(kapali ? gizliBellek().filter((s) => s !== cur) : [...gizliBellek(), cur])
        open_(cur)
      } }) : null,
      el('button', { className: 'link', textContent: mem.text ? t('edit') : t('addMem'), onclick: (e) => bellekDuzenle(e.target.closest('.mem'), mem) })),
    kapali ? null : govde)
}

function bellekDuzenle(panel, mem) {
  const ta = el('textarea', { className: 'mem-edit', value: mem.text, spellcheck: false, placeholder: t('memPlaceholder') })
  MD.bind(ta, post, say)
  ta.onkeydown = (e) => { if (e.key === 'Escape') open_(cur) }
  panel.replaceChildren(
    el('div', { className: 'mem-bar' },
      el('span', { className: 'etiket', textContent: t('memory') }),
      el('span', { className: 'yol', textContent: t('memTools') }),
      el('button', { className: 'link', textContent: t('cancel'), onclick: () => open_(cur) }),
      el('button', { className: 'link ok', textContent: t('save'), onclick: () => bellekKaydet(ta, mem) })),
    ta)
  ta.focus()
}

async function bellekKaydet(ta, mem) {
  try {
    await api(`/projects/${cur}/memory`, { method: 'PUT', body: JSON.stringify({ text: ta.value, expect: mem.text, heading: I18N.lang === 'tr' ? 'Bellek' : 'Memory' }) })
    open_(cur)
    say(t('memSaved'))
  } catch (e) {
    say(e.status === 409 ? t('memConflict') : t('failed', { e: e.message }))
  }
}

// Ekleme satiri da markdown biliyor: Ctrl+B/I/K ve panodan resim yapistirma.
function ekleKutusu(value) {
  const i = kutu({ name: 'text', value, placeholder: t('newLine'), required: true },
    (ta) => ta.form.requestSubmit())
  MD.bind(i, post, say)
  return i
}

const kopyala = (it) =>
  el('button', { className: 'cp', textContent: '⧉', title: t('copyLine'), onclick: () => navigator.clipboard.writeText(it.text).then(() => say(t('copied')), () => say(t('copyFailed'))) })

// Markdown satir icinde gosterilir (kalin, kod, bag, resim); duzenlerken ham metin.
const yazi = (it, props) => {
  const s = el('span', { className: 'txt', ...props })
  s.append(MD.render(it.text, it.kind !== 'task'))
  return s
}

function row(it, changed, ilkBaslik) {
  const ln = el('span', { className: 'ln', ariaHidden: 'true', textContent: String(it.i + 1) })
  // Metin secerken duzenlemeye girmesin: parcayi kopyalamak icin secip birakmak yetsin. Baglanti acilir, duzenlemez.
  const txt = yazi(it, { onclick: (e) => !e.target.closest('a') && getSelection().isCollapsed && edit(it, txt) })
  const islem = (...once) => el('span', { className: 'ops' }, ...once, kopyala(it),
    el('button', { className: 'x', textContent: '×', title: t('delLine'), onclick: () => del(it) }))
  const mark = (c) => c + (changed ? ' changed' : '') + (hi === it.text ? ' hit' : '')

  if (it.kind === 'heading') // ilk baslik zaten sayfanin basligi
    return ilkBaslik ? null : el('li', { className: mark('head h' + it.level) },
      ln, el('span', { className: 'box', ariaHidden: 'true', textContent: '#'.repeat(it.level) }), txt, islem())
  // Girintili satir (ic ice madde) ekranda da girintili dursun.
  const gir = (li) => (it.indent ? (li.style.setProperty('--ind', Math.min(it.indent, 16)), li) : li)

  if (it.kind === 'text')
    return it.text.trim() ? gir(el('li', { className: mark('note') }, ln, txt, islem())) : null

  const id = 'l' + it.i
  const tick = el('input', { type: 'checkbox', className: 'tick', id, checked: it.done, ariaLabel: it.text, onchange: () => patch(it, { done: tick.checked }) })
  return gir(el('li', { className: mark('task' + (it.done ? ' done' : '')) },
    ln, tick,
    el('label', { className: 'box', htmlFor: id, ariaHidden: 'true', textContent: it.done ? '[x]' : '[ ]' }),
    txt,
    islem(
      el('button', { className: 'mv', textContent: '↑', title: t('up'), onclick: () => patch(it, { move: 'up' }) }),
      el('button', { className: 'mv', textContent: '↓', title: t('down'), onclick: () => patch(it, { move: 'down' }) }),
      el('button', { className: 'mv', textContent: '→', title: t('moveTo'), onclick: (e) => tasi(it, e.target) }))))
}

// Satiri baska projeye tasi: dugmenin yerine proje listesi acilir.
async function tasi(it, dugme) {
  const list = await api('/projects').catch(() => [])
  const sec = el('select', { className: 'tasi' },
    el('option', { value: '', textContent: t('toProject') }),
    ...list.filter((p) => p.slug !== cur).map((p) => el('option', { value: p.slug, textContent: p.title })))
  sec.onchange = () => {
    if (!sec.value) return open_(cur)
    const ad = sec.options[sec.selectedIndex].textContent
    patch(it, { to: sec.value }).then(() => say(`→ ${ad}`))
  }
  sec.onblur = () => open_(cur)
  dugme.replaceWith(sec)
  sec.focus()
}

const patch = (it, body) =>
  api(`/projects/${cur}/tasks/${it.i}`, { method: 'PATCH', body: JSON.stringify({ expect: it.text, ...body }) }).then(() => open_(cur), oops)

const del = (it) => {
  if (!confirm(t('confirmDel', { text: it.text }))) return
  api(`/projects/${cur}/tasks/${it.i}?expect=${encodeURIComponent(it.text)}`, { method: 'DELETE' }).then(() => open_(cur), oops)
}

function edit(it, node) {
  const inp = kutu({ className: 'txt edit', value: it.text }, () => inp.blur())
  node.replaceWith(inp)
  buyut(inp)
  inp.focus()
  inp.select()
  inp.onblur = () => (inp.value.trim() && inp.value !== it.text ? patch(it, { text: inp.value }) : open_(cur))
  inp.addEventListener('keydown', (e) => { if (e.key === 'Escape') { inp.onblur = null; open_(cur) } })
}

async function addTask(e) {
  e.preventDefault()
  const f = e.target.elements
  const kind = f.kind.value
  let text = f.text.value
  // tarih ilk satira (gorev satiri o); elle yazilmis tarih varsa o gecerli. Not satirinin tarihi olmaz.
  if (gun != null && kind !== 'note') text = text.trim().replace(/^.*/, (ilk) => (/@\d{4}-\d{2}-\d{2}/.test(ilk) ? ilk : `${ilk.trimEnd()} @${bugun(gun)}`))
  try {
    await api(`/projects/${cur}/tasks`, { method: 'POST', body: JSON.stringify({ text, kind }) })
  } catch (err) { return oops(err) } // yazilan kutuda kalir
  f.text.value = ''
  gun = null
  await open_(cur)
  $('main').scrollTop = $('main').scrollHeight // eklenen satir listenin sonunda
  document.querySelector('.add')?.elements.text.focus()
}

function renameProject(p, node) {
  const inp = el('input', { className: 'edit', value: p.title })
  node.replaceWith(inp)
  inp.focus()
  inp.select()
  const done = async () => {
    inp.onblur = null
    if (!inp.value.trim() || inp.value === p.title) return open_(cur)
    const { slug } = await api('/projects/' + p.slug, { method: 'PATCH', body: JSON.stringify({ title: inp.value }) }).catch((e) => (oops(e), {}))
    if (!slug) return
    if (slug === cur) open_(cur)
    else location.hash = slug // dosya adi da degisti
  }
  inp.onblur = done
  inp.onkeydown = (e) => {
    if (e.key === 'Enter') inp.blur()
    if (e.key === 'Escape') { inp.onblur = null; open_(cur) }
  }
}

function trashProject(slug) {
  if (!confirm(t('confirmTrash', { slug }))) return
  api('/projects/' + slug, { method: 'DELETE' }).then(() => {
    cur = null
    view = null
    location.hash = ''
    $('main').replaceChildren(...welcome())
    loadProjects()
    say(`${slug} → notes/.trash`)
  }, oops)
}

$('newp').onsubmit = async (e) => {
  e.preventDefault()
  const i = e.target.elements.title
  const { slug } = await api('/projects', { method: 'POST', body: JSON.stringify({ title: i.value }) }).catch((err) => (say(t('failed', { e: err.message })), {}))
  i.value = ''
  if (slug) location.hash = slug
}

/* --- bitmisleri gizle --- */
const hidden = () => localStorage.notixHideDone === '1'
function toggleDone() {
  localStorage.notixHideDone = hidden() ? '0' : '1'
  document.body.classList.toggle('hide-done', hidden())
  open_(cur)
}
document.body.classList.toggle('hide-done', hidden())

/* --- arama --- */
const find = $('find')
const finding = () => find.value.trim().length > 1
let findT
find.oninput = () => { clearTimeout(findT); findT = setTimeout(runFind, 150) }
find.onkeydown = (e) => { if (e.key === 'Escape') { find.value = ''; runFind() } }

async function runFind() {
  if (!finding()) return cur ? open_(cur) : $('main').replaceChildren(...welcome())
  const hits = await api('/search?q=' + encodeURIComponent(find.value.trim())).catch(() => [])
  $('main').replaceChildren(
    el('header', {}, el('h2', { textContent: `“${find.value.trim()}”` }), el('span', { className: 'meta', textContent: t('lines', { n: hits.length }) })),
    hits.length
      ? el('ul', { className: 'hits' }, hits.map((h) =>
        el('li', { onclick: () => go(h.slug, h.text) },
          el('span', { className: 'where', textContent: h.project }),
          el('span', { className: 'box', ariaHidden: 'true', textContent: h.kind === 'task' ? (h.done ? '[x]' : '[ ]') : '¶' }),
          el('span', { className: 'txt' + (h.done ? ' off' : ''), textContent: h.text }))))
      : el('p', { className: 'empty', textContent: t('noHits') }))
}

function go(slug, text) {
  find.value = ''
  hi = text
  if (location.hash.slice(1) === slug) open_(slug)
  else location.hash = slug
}

/* --- belge modu: dosyanin tamami markdown olarak. Not, bellek, resim, baslik --- */
let editing = false
const post = (p, body) => api(p, { method: 'POST', body: JSON.stringify(body) })

async function openDoc() {
  const proje = cur
  const { text } = await api(`/projects/${proje}/raw`).catch((e) => (say(t('failed', { e: e.message })), {}))
  if (text == null) return
  editing = true

  const ta = el('textarea', { className: 'doc', value: text, spellcheck: false })
  MD.bind(ta, post, say)
  const dosya = el('input', { type: 'file', accept: 'image/*', hidden: true, onchange: async (e) => {
    const f = e.target.files[0]; e.target.value = ''
    if (f) try { MD.wrap(ta, await MD.upload(f, post), '') } catch (err) { say(t('imgFailed', { e: err.message })) }
  } })
  const dugme = (etiket, ipucu, is) => el('button', { className: 'link', textContent: etiket, title: ipucu, onclick: is })

  $('main').replaceChildren(
    el('header', {},
      el('span', { className: 'hash', ariaHidden: 'true', textContent: '#' }),
      el('h2', { textContent: proje }),
      el('span', { className: 'meta', textContent: t('docMeta') }),
      el('button', { className: 'link', textContent: t('cancel'), onclick: () => kapat(ta, text) }),
      el('button', { className: 'link ok', textContent: t('save'), onclick: () => saveDoc(ta, text) })),
    el('div', { className: 'tools' },
      dugme('H1', t('tH1'), () => MD.prefix(ta, '# ')),
      dugme('H2', t('tH2'), () => MD.prefix(ta, '## ')),
      dugme('B', t('tB'), () => MD.wrap(ta, '**')),
      dugme('I', t('tI'), () => MD.wrap(ta, '*')),
      dugme(t('tCodeL'), t('tCode'), () => MD.wrap(ta, '`')),
      dugme('•', t('tList'), () => MD.prefix(ta, '- ')),
      dugme('[ ]', t('tTodo'), () => MD.prefix(ta, '- [ ] ')),
      dugme(t('tLinkL'), t('tLink'), () => MD.wrap(ta, '[', '](https://)')),
      dugme(t('tImgL'), t('tImg'), () => dosya.click()),
      dosya),
    ta,
    el('p', { className: 'hint', textContent: t('docHint2') }))
  ta.focus()
}

const kapat = (ta, eski) => {
  if (ta.value !== eski && !confirm(t('unsaved'))) return
  editing = false
  open_(cur)
}

async function saveDoc(ta, eski) {
  try {
    await api(`/projects/${cur}/raw`, { method: 'PUT', body: JSON.stringify({ text: ta.value, expect: eski }) })
    editing = false
    open_(cur)
    say(t('docSaved'))
  } catch (e) {
    // 409'da editoru kapatma: kullanicinin yazdigi kaybolmasin.
    say(e.status === 409 ? t('docConflict') : t('failed', { e: e.message }))
  }
}

/* --- cop kutusu --- */
const when = (ms) => new Date(ms).toLocaleString(I18N.lang, { dateStyle: 'short', timeStyle: 'short' })

async function showTrash() {
  cur = null // poll bu ekrani ezmesin
  view = showTrash
  location.hash = ''
  const bin = await api('/trash').catch((e) => (say(t('failed', { e: e.message })), []))
  $('main').replaceChildren(
    el('header', {},
      el('span', { className: 'hash', ariaHidden: 'true', textContent: '#' }),
      el('h2', { textContent: t('trash') }),
      el('span', { className: 'meta', textContent: t('trashMeta', { n: bin.length }) })),
    bin.length
      ? el('ul', { className: 'bin' }, bin.map((b) =>
        el('li', {},
          el('span', { className: 'when', textContent: when(b.at) }),
          el('span', { className: 'txt' },
            el('span', { className: 'name', textContent: b.title }),
            el('span', { className: 'file', textContent: t('trashFile', { file: b.file, open: t('qOpen', { n: b.open }), done: t('nDone', { n: b.done }) }) })),
          el('button', { className: 'link', textContent: t('restore'), onclick: () => restore(b) }),
          el('button', { className: 'link warn', textContent: t('purge'), onclick: () => purge(b) }))))
      : el('p', { className: 'empty', textContent: t('trashEmpty') }),
    el('p', { className: 'hint', textContent: t('trashHint') }))
  loadProjects()
}

async function restore(b) {
  const { slug } = await api(`/trash/${encodeURIComponent(b.file)}/restore`, { method: 'POST' }).catch((e) => (say(t('failed', { e: e.message })), {}))
  if (!slug) return
  say(t(slug === b.file.replace(/-\d+\.md$/, '') ? 'restored' : 'restoredAs', { slug }))
  showTrash()
}

async function purge(b) {
  if (!confirm(t('confirmPurge', b))) return
  await api(`/trash/${encodeURIComponent(b.file)}`, { method: 'DELETE' }).catch((e) => say(t('failed', { e: e.message })))
  showTrash()
}

$('bin').onclick = showTrash

/* --- bugun: tum projelerden tarihi gelmis acik isler (@YYYY-MM-DD) --- */
async function showToday() {
  cur = null // poll bu ekrani ezmesin
  view = showToday
  location.hash = ''
  const g = bugun()
  const hits = await api('/due?d=' + g).catch((e) => (say(t('failed', { e: e.message })), []))
  $('main').replaceChildren(
    el('header', {},
      el('span', { className: 'hash', ariaHidden: 'true', textContent: '#' }),
      el('h2', { textContent: t('today') }),
      el('span', { className: 'meta', textContent: t('todayMeta', { d: g, n: hits.length }) })),
    hits.length
      ? el('ul', { className: 'hits' }, hits.map((h) =>
        el('li', { onclick: () => go(h.slug, h.text) },
          el('span', { className: 'where', textContent: h.project }),
          el('span', { className: 'box', ariaHidden: 'true', textContent: '[ ]' }),
          el('span', { className: 'txt' }, MD.render(h.text)))))
      : el('p', { className: 'empty', textContent: t('todayEmpty') }),
    el('p', { className: 'hint', textContent: t('todayHint') }))
  loadProjects()
}

$('today').onclick = showToday

/* --- disa/ice aktarma: veriyi baska makineye tasimak icin --- */
$('exp').onclick = async () => {
  const bundle = await api('/export').catch((e) => (say(t('failed', { e: e.message })), null))
  if (!bundle) return
  const url = URL.createObjectURL(new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' }))
  const a = el('a', { href: url, download: `notix-${new Date().toISOString().slice(0, 10)}.json` })
  document.body.append(a)
  a.click()
  a.remove()
  URL.revokeObjectURL(url)
  say(t('exported', { n: Object.keys(bundle.files).length }))
}

$('imp').onclick = () => $('file').click()
$('file').onchange = async (e) => {
  const files = {}
  for (const f of e.target.files) {
    const text = await f.text()
    if (f.name.endsWith('.json')) Object.assign(files, JSON.parse(text).files || JSON.parse(text))
    else files[f.name.replace(/\.md$/i, '')] = text
  }
  e.target.value = ''
  const n = Object.keys(files).length
  if (!n || !confirm(t('confirmImport', { n }))) return
  const r = await api('/import', { method: 'POST', body: JSON.stringify({ files }) }).catch((err) => (say(t('failed', { e: err.message })), null))
  if (!r) return
  say(t('imported', { n: r.written }) + (r.replaced.length ? t('importedRep', { n: r.replaced.length }) : ''))
  loadProjects()
  if (cur) open_(cur)
}


/* --- ayarlar: gorunum, kisayollar, uygulama, AI ajanlari --- */
const LABEL = { quickAdd: 'kQuickAdd', find: 'kFind', add: 'kAdd', hideDone: 'kHideDone', help: 'kHelp' }
const OPT = { openAtLogin: 'oOpenAtLogin', autoUpdate: 'oAutoUpdate', backup: 'oBackup', notify: 'oNotify' }
let keys = {}
let desktop = false // Electron içinde mi (masaüstü seçenekleri ancak o zaman anlamlı)
let choices = { lang: ['auto'], theme: ['dark'], accent: ['patina'] } // /api/config doldurur
let info = {} // /api/info: dir, version, mcp, foreignRepo
let update = null // /api/update sonucu, yeni sürüm varsa
let cap = null // hangi kisayol yakalama modunda
let dirNote = false // klasor varsayilana dondu, yeniden baslatma bekliyor

// Tarayici olayindan Electron accelerator metni: yakalama da eslestirme de bunu kullanir.
function accel(e) {
  const k = e.key
  if (['Control', 'Alt', 'Shift', 'Meta', 'Dead'].includes(k)) return ''
  const named = k.length > 1 || /[a-z0-9]/i.test(k)
  return [e.ctrlKey && 'Control', e.altKey && 'Alt', e.shiftKey && named && 'Shift', e.metaKey && 'Super',
    k.length === 1 ? k.toUpperCase() : k].filter(Boolean).join('+')
}

const run = {
  find: () => find.focus(),
  add: () => document.querySelector('.add textarea')?.focus(),
  hideDone: () => toggleDone(),
  help: () => showKeys(),
}

addEventListener('keydown', (e) => {
  if (cap) {
    e.preventDefault()
    if (e.key === 'Escape') { cap = null; return showKeys() }
    const a = accel(e)
    // hizli ekleme sistem genelinde yakalanir: degistiricisiz tek tus butun uygulamalarda yutulurdu, yakalama surer
    if (a && (cap !== 'quickAdd' || /(^|\+)(Control|Alt|Super|F\d{1,2})(\+|$)/.test(a))) saveKey(cap, a)
    return
  }
  const a = accel(e)
  if (!a) return
  const typing = /^(INPUT|SELECT|TEXTAREA)$/.test(e.target.tagName)
  if (typing && !e.ctrlKey && !e.altKey && !e.metaKey) return // yazarken tek harfli kisayol calismasin
  for (const [name, k] of Object.entries(keys))
    if (k === a && run[name]) { e.preventDefault(); return run[name]() }
})

// index.html'deki sabit metinler: acilista ve dil degisince.
function statik() {
  $('newp').elements.title.placeholder = t('newProject')
  $('newp').querySelector('button').title = t('openProject')
  find.placeholder = keys.find ? t('searchKey', { k: keys.find }) : t('search')
  find.setAttribute('aria-label', t('searchAll'))
  $('today').querySelector('.name').textContent = t('today')
  $('bin').querySelector('.name').textContent = t('trash')
  $('exp').textContent = t('export')
  $('imp').textContent = t('import')
  $('help').textContent = '⚙ ' + t('settings')
  $('help').title = t('settingsKey', { k: keys.help || '?' })
  $('keys').setAttribute('aria-label', t('settings'))
  guncelleBag()
  const w = $('where').firstChild
  if (w) w.title = t('openDir')
}

const redraw = () => (finding() ? runFind() : cur ? open_(cur) : view ? view() : $('main').replaceChildren(...welcome()))

function applyKeys(next) {
  keys = next
  I18N.look(keys) // tema/vurgu hemen; localStorage'a da yazar (acilista yanip sonmesin)
  const dil = keys.lang !== I18N.pick
  if (dil) I18N.set(keys.lang)
  statik()
  if (dil) redraw()
  else if (!cur && !view && !finding()) $('main').replaceChildren(...welcome()) // acilis ekranindaki kısayol yazisi guncel kalsin
}

function showKeys() {
  const d = $('keys')
  const odak = document.activeElement?.id // yeniden cizince odak (ornegin renk grubunda) kaybolmasin
  const secici = (name, ad) => el('select', { id: 'set-' + name, onchange: (e) => saveOpt(name, e.target.value) },
    choices[name].map((v) => el('option', { value: v, textContent: ad(v), selected: keys[name] === v })))
  const satir = (name, ...ic) => el('div', { className: 'row' }, el('label', { htmlFor: 'set-' + name, textContent: t(name === 'lang' ? 'language' : name) }), ...ic)
  const renk = (v) => {
    const r = el('input', { type: 'radio', name: 'accent', id: 'acc-' + v, checked: keys.accent === v, title: t('ac_' + v), ariaLabel: t('ac_' + v), onchange: () => saveOpt('accent', v) })
    r.dataset.accent = v // ornek kendi rengini style.css'ten alir
    return r
  }
  const mcp = el('button', { textContent: t('copyMcp'), disabled: !info.mcp, onclick: () =>
    navigator.clipboard.writeText(JSON.stringify({ mcpServers: { notix: info.mcp } }, null, 2))
      .then(() => (mcp.textContent = t('mcpCopied')), () => say(t('copyFailed'))) })

  d.replaceChildren(
    el('h3', { textContent: t('look') }),
    satir('lang', secici('lang', (v) => (v === 'auto' ? t('auto') : I18N.NAMES[v] || v))),
    satir('theme', secici('theme', (v) => t('th_' + v))),
    el('div', { className: 'row' }, el('span', { textContent: t('accent') }),
      el('div', { className: 'swatches', role: 'radiogroup', ariaLabel: t('accent') }, choices.accent.map(renk))),

    el('h3', { textContent: t('shortcuts') }),
    el('table', {}, el('tbody', {}, ...Object.keys(LABEL).map((name) =>
      el('tr', { className: cap === name ? 'capturing' : '' },
        el('td', { textContent: t(LABEL[name]) }),
        el('td', {}, el('code', { textContent: cap === name ? t('pressKeys') : keys[name] || '—' })),
        el('td', {}, el('button', { className: 'link', textContent: cap === name ? t('cancelLow') : t('change'), onclick: () => { cap = cap === name ? null : name; showKeys() } })))))),
    el('p', { className: 'hint', textContent: t('keysHint') }),

    ...(desktop ? [
      el('h3', { textContent: t('app') }),
      ...Object.entries(OPT).map(([name, text]) => el('label', { className: 'opt' },
        el('input', { type: 'checkbox', id: 'opt-' + name, checked: !!keys[name], onchange: (e) => saveOpt(name, e.target.checked) }), ' ' + t(text))),
      info.foreignRepo && keys.backup ? el('p', { className: 'hint', textContent: t('backupForeign') }) : null,
      el('div', { className: 'row' }, el('span', { textContent: t('folder') }),
        el('span', { className: 'dir', textContent: info.dir || '' }),
        el('button', { className: 'link', id: 'set-pick', textContent: t('changeDir'), onclick: pickDir }),
        keys.dir ? el('button', { className: 'link', textContent: t('defaultDir'), onclick: () => saveOpt('dir', '').then((r) => { dirNote = !!r; showKeys() }) }) : null),
      dirNote ? el('p', { className: 'hint', textContent: t('restartNote') }) : null,
      el('p', { className: 'hint' }, t('version', { v: info.version || '?' }),
        ' · ', update?.available ? el('button', { className: 'link', type: 'button', disabled: guncelleniyor, textContent: guncelleMetni(), onclick: guncelle })
          : el('button', { className: 'link', type: 'button', textContent: t('checkUpdate'), onclick: () => checkUpdate(true) })),
    ].filter(Boolean) : []), // replaceChildren null'i yazi olarak basar

    el('h3', { textContent: t('ai') }),
    el('p', { className: 'hint', textContent: t('mcpHint') }),
    el('p', {}, mcp),
    el('form', { method: 'dialog', className: 'end' },
      el('button', { type: 'button', className: 'link', textContent: t('guideAgain'), onclick: () => { d.close(); rehber() } }),
      el('button', { textContent: t('close') })))
  if (!d.open) d.showModal()
  if (odak) $(odak)?.focus()
}

async function saveKey(name, a) {
  const r = await api('/config', { method: 'PUT', body: JSON.stringify({ [name]: a }) }).catch((e) => (say(t('failed', { e: e.message })), null))
  cap = null
  if (!r) return showKeys()
  applyKeys(r.keys)
  showKeys()
  if (name === 'quickAdd' && r.bound === false) say(t('keyTaken', { k: a }))
}

// Gonderilmeyen alanlar sunucuda eskisi gibi kalir; sadece degisen alan gider.
async function saveOpt(name, v) {
  const r = await api('/config', { method: 'PUT', body: JSON.stringify({ [name]: v }) }).catch((e) => (say(t('failed', { e: e.message })), null))
  if (r) applyKeys(r.keys)
  showKeys()
  return r
}

// Electron klasor penceresini acar; secilirse uygulama kendini yeniden baslatir.
async function pickDir() {
  const r = await api('/pick', { method: 'POST' }).catch((e) => (say(t('failed', { e: e.message })), null))
  if (r?.dir) { info.dir = r.dir; showKeys(); say(t('restarting')) }
}

// Yeni surum varken kenar sutununda kalici dugme: toast 3 saniyede gider, kaciran gormezdi.
function guncelleBag() {
  const n = $('upd')
  n.hidden = !update?.available
  n.disabled = guncelleniyor
  if (!n.hidden) n.textContent = guncelleMetni()
}
let guncelleniyor = false
const guncelleMetni = () => t(guncelleniyor ? 'updating' : update.install ? 'updateNow' : 'newVersion', { v: update.latest })

// Indirir, kurar, uygulama yeniden acilir. Kurulamayan yerde (macOS, tarayici) ya da hata olunca indirme sayfasi.
async function guncelle() {
  if (!update.install) return window.open(update.url, '_blank', 'noreferrer')
  const ciz = (v) => { guncelleniyor = v; guncelleBag(); if ($('keys').open) showKeys() }
  const iste = (install) => api('/update', { method: 'POST', body: JSON.stringify({ v: update.latest, install }) })
  ciz(true)
  try {
    await iste(false)
    const yarim = editing || [...document.querySelectorAll('#main textarea, #main input.edit')].some((n) => n.value.trim())
    if (yarim && !confirm(t('unsaved'))) return ciz(false)
    await iste(true) // uygulama birazdan kapanir, dugme "guncelleniyor"da kalir
  } catch {
    update.install = false // dugme artik indirme sayfasini acar
    ciz(false)
    say(t('installFailed'))
  }
}
$('upd').onclick = guncelle

async function checkUpdate(elle) {
  const once = update?.latest
  const u = await api('/update').catch(() => null)
  if (u || elle) update = u // sessiz denetim ag yokken bilinen surumu unutmasin
  guncelleBag()
  if (update?.available) { if (elle || update.latest !== once) say(t('updateAvail', { v: update.latest })) }
  else if (elle) say(t(update ? 'upToDate' : 'updateFailed')) // acilistaki denetim sessiz kalir
  if (elle) showKeys()
}

$('help').onclick = showKeys
$('keys').addEventListener('close', () => { cap = null })

/* --- ilk acilis rehberi: ilgili oge halkayla vurgulanir, gerisi kararir --- */
// on: sirayla denenen seciciler, ilk gorunen vurgulanir; hicbiri yoksa kart ortada.
const ADIM = [
  { t: 'g1t', b: 'g1b' },
  { t: 'g2t', b: 'g2b', on: ['#newp'] },
  { t: 'g3t', b: 'g3b', on: ['.add', '#projects', '#main .empty'] }, // proje yoksa liste bos: hos geldin yazisi
  { t: 'today', b: 'g4b', on: ['#today'] },
  { t: 'g5t', b: 'g5b', on: ['#find'] },
  { t: 'settings', b: 'g6b', on: ['#help'] },
  { t: 'ai', b: 'g7b', on: ['#where'] },
]
const dar = matchMedia('(max-width: 760px)')

function rehber() {
  if ($('guide')) return
  let i = 0
  const once = document.activeElement
  const halka = el('div', { className: 'g-ring' })
  const sayac = el('span', { className: 'g-step' })
  const baslik = el('h3', { id: 'g-title' })
  const metin = el('p', { id: 'g-body' })
  const bAtla = el('button', { className: 'link', onclick: () => bitir() })
  const bGeri = el('button', { className: 'link', onclick: () => git(-1) })
  const bIleri = el('button', { className: 'go', onclick: () => git(1) })
  const kart = el('div', { className: 'g-card', role: 'dialog', tabIndex: -1 },
    el('div', { ariaLive: 'polite' }, sayac, baslik, metin),
    el('div', { className: 'g-bar' }, bAtla, el('span', { className: 'g-gap' }), bGeri, bIleri))
  kart.setAttribute('aria-modal', 'true')
  kart.setAttribute('aria-labelledby', 'g-title')
  kart.setAttribute('aria-describedby', 'g-body')
  const kok = el('div', { id: 'guide' }, halka, kart)
  // arka plan tiklanamaz/odaklanamaz; odak kartta kalir
  const kapali = [...document.body.children].filter((n) => !n.inert)
  kapali.forEach((n) => (n.inert = true))
  document.body.append(kok)
  kok.onmousedown = (e) => { if (!kart.contains(e.target)) e.preventDefault() }
  kok.addEventListener('keydown', (e) => {
    e.stopPropagation() // uygulama kisayollari rehberin altinda calismasin
    if (e.key === 'Escape') { e.preventDefault(); bitir() }
    else if (e.key === 'ArrowRight' || (e.key === 'Enter' && e.target === kart)) { e.preventDefault(); git(1) }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); git(-1) }
  })

  const hedef = () => ADIM[i].on?.map((s) => document.querySelector(s)).find((n) => n?.offsetWidth && n.offsetHeight)
  const yerlestir = () => {
    const h = hedef()
    kok.classList.toggle('free', !h)
    const p = 6, r = h ? h.getBoundingClientRect() : null
    const k = r ? { x: r.left - p, y: r.top - p, w: r.width + 2 * p, h: r.height + 2 * p } : { x: innerWidth / 2, y: innerHeight / 2, w: 0, h: 0 }
    Object.assign(halka.style, { left: k.x + 'px', top: k.y + 'px', width: k.w + 'px', height: k.h + 'px' })
    kok.classList.toggle('top', !!h && k.y + k.h / 2 > innerHeight / 2) // dar ekranda oge alttaysa kart uste
    if (!h || dar.matches) return (kart.style.left = kart.style.top = '') // CSS: ortada / altta tam genislik
    const c = kart.getBoundingClientRect(), m = 12
    let x = k.x + k.w + m, y = k.y // once sagina
    if (x + c.width > innerWidth - m) { x = k.x; y = k.y + k.h + m } // sigmazsa altina
    if (y + c.height > innerHeight - m) y = k.y - c.height - m // o da sigmazsa ustune
    kart.style.left = Math.max(m, Math.min(x, innerWidth - c.width - m)) + 'px'
    kart.style.top = Math.max(m, Math.min(y, innerHeight - c.height - m)) + 'px'
  }
  const izle = new ResizeObserver(() => yerlestir())

  function ciz() {
    const son = i === ADIM.length - 1
    sayac.textContent = `${i + 1}/${ADIM.length}`
    baslik.textContent = t(ADIM[i].t)
    metin.textContent = t(ADIM[i].b, { k: keys.quickAdd || 'Control+Alt+N', s: t('settings'), m: t('copyMcp') })
    bAtla.textContent = t('gSkip'); bAtla.hidden = son
    bGeri.textContent = t('gBack'); bGeri.hidden = i === 0
    bIleri.textContent = t(son ? 'gStart' : 'gNext')
    izle.disconnect()
    const h = hedef()
    if (h) { izle.observe(h); h.scrollIntoView({ block: dar.matches ? 'center' : 'nearest' }) } // dar ekranda kart altta: oge ortada kalsin
    yerlestir()
    bIleri.focus()
  }
  const git = (d) => (i + d < 0 ? null : i + d >= ADIM.length ? bitir() : ((i += d), ciz()))
  function bitir() {
    localStorage.notixGuide = '1'
    izle.disconnect()
    removeEventListener('resize', yerlestir)
    removeEventListener('scroll', yerlestir, true)
    kok.remove()
    kapali.forEach((n) => (n.inert = false))
    once?.focus?.()
  }
  addEventListener('resize', yerlestir)
  addEventListener('scroll', yerlestir, true)
  ciz()
}

const welcome = () => [
  el('p', { className: 'empty', textContent: t('welcome') }),
  el('p', { className: 'hint' }, el('kbd', { textContent: keys.quickAdd || 'Control+Alt+N' }), t('welcomeKey')),
]

// Sayfa file:// baglantisi acamiyor; klasoru Electron aciyor. Tarayicida acilmaz,
// o zaman yol panoya kopyalanir.
const openDir = (dir) => api('/open', { method: 'POST' })
  .then((r) => r.ok || navigator.clipboard.writeText(dir).then(() => say(t('openDirFail')), () => say(dir)))
  .catch((e) => say(t('failed', { e: e.message })))

addEventListener('hashchange', () => open_(decodeURIComponent(location.hash.slice(1))))

// AI veya editör dosyayı değiştirirse ekran kendiliğinden tazelensin.
const tazele = () => {
  if (document.hidden || editing || /^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement?.tagName) || $('keys').open) return
  cur ? open_(cur, true).catch(() => {}) : loadProjects().catch(() => {})
}
setInterval(tazele, 5000) // SSE kopuksa yedek
// Sunucu her not degisiminde haber verir; atlanan olayi poll zaten yakalar. Kopunca EventSource kendisi baglanir.
new EventSource('/api/events?t=' + encodeURIComponent(localStorage.notixToken || '')).onmessage = tazele

api('/info')
  .then((i) => { info = i; $('where').replaceChildren(
    el('button', { className: 'link', title: t('openDir'), textContent: i.dir, onclick: () => openDir(i.dir) })) })
  .catch(() => {})

api('/config').then((c) => {
  desktop = c.desktop
  if (c.choices) choices = c.choices
  applyKeys(c.keys)
  if (desktop && c.keys.autoUpdate) checkUpdate()
  setInterval(() => desktop && keys.autoUpdate && checkUpdate(), 6 * 36e5) // uygulama gunlerce tepside kalir
}).catch(() => {})

statik()
$('main').replaceChildren(...welcome())
loadProjects()
  .then(() => open_(decodeURIComponent(location.hash.slice(1))))
  .then(() => { if (!localStorage.notixGuide) rehber() })
  .catch((e) => $('main').replaceChildren(el('p', { className: 'empty', textContent: t('noConnect', { e: e.message }) })))
