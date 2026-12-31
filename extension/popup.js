const $ = (id) => document.getElementById(id);
const port = chrome.runtime.connect({ name: 'popup' });
let tab, candidates = [], pageSubs = [], video, req;

const el = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};
const size = (b) => (b >= 1e9 ? `${(b / 1e9).toFixed(2)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.round(b / 1e3)} KB`);
const time = (s) => [s / 3600, (s / 60) % 60, s % 60].map(Math.floor).map((n, i) => (i ? String(n).padStart(2, '0') : n)).join(':').replace(/^0:0?/, '');

function look(list) {
  candidates = list;
  req = crypto.randomUUID();
  $('video').hidden = $('other').hidden = true;
  $('status').hidden = false;
  $('status').className = '';
  $('status').textContent = 'Looking for a video on this page…';
  port.postMessage({ cmd: 'inspect', req, candidates });
}

function showVideo(v) {
  video = v;
  candidates = candidates.slice(v.index + 1);
  // A bare stream only knows itself as "master" or "index"; the page has the real title.
  video.name = v.source.page && !v.generic ? v.title : tab.title || v.title;
  $('title').textContent = video.name;
  $('length').textContent = v.duration ? time(v.duration) : '';
  $('quality').replaceChildren(
    new Option('Best', 'best'),
    ...v.heights.filter((h) => h >= 144).map((h) => new Option(`${h}p`, h)),
    new Option('Audio only (MP3)', 'audio'),
    new Option('Subtitles only', 'subs'),
  );
  const names = new Intl.DisplayNames(undefined, { type: 'language', fallback: 'code' });
  for (const s of [...v.subs, ...v.autoSubs]) {
    if (s.name === s.lang) try { s.name = names.of(s.lang); } catch { /* not a standard code */ }
  }
  const none = new Option('None', '');
  const group = (label, list, make) => (list.length ? [el('optgroup', { label }, ...list.map(make))] : []);
  const byName = (a, b) => a.name.localeCompare(b.name);
  $('subs').replaceChildren(none,
    ...group('From the video', v.subs.sort(byName), (s) => new Option(s.name, JSON.stringify({ lang: s.lang }))),
    ...group('Found on this page', pageSubs, (s) => new Option(decodeURIComponent(new URL(s.url).pathname.split('/').pop()), JSON.stringify({ page: s.url }))),
    ...group('Automatic', v.autoSubs.sort(byName), (s) => new Option(s.name, JSON.stringify({ lang: s.lang, auto: true }))));
  const has = $('subs').options.length > 1;
  $('subs').disabled = !has;
  if (!has) { none.text = 'None available'; $('quality').lastElementChild.remove(); }
  $('status').hidden = true;
  $('video').hidden = false;
  $('other').hidden = !candidates.length;
}

$('quality').onchange = () => {
  if ($('quality').value === 'subs' && !$('subs').value) $('subs').selectedIndex = 1;
};
$('other').onclick = () => look(candidates);

$('video').onsubmit = async (e) => {
  e.preventDefault();
  let sub = $('subs').value ? JSON.parse($('subs').value) : null;
  if (sub?.page) {
    try {
      const r = await fetch(sub.page, { credentials: 'omit' });
      const text = await r.text();
      if (!r.ok || text.length > 5_000_000) throw 0;
      const code = /(?:^|[._-])([a-z]{2,3}(?:-[A-Za-z]{2,4})?)\.(?:vtt|srt)$/.exec(new URL(sub.page).pathname)?.[1];
      sub = { lang: code || 'sub', text };
    } catch {
      $('status').hidden = false;
      $('status').className = 'bad';
      $('status').textContent = 'Those subtitles could not be read. Choose None to download the video alone.';
      return;
    }
  }
  if ($('quality').value === 'subs' && !sub) return $('subs').focus();
  port.postMessage({ cmd: 'download', source: video.source, title: video.name, quality: $('quality').value, sub });
};

function showJobs(jobs) {
  $('jobs').replaceChildren(...jobs.map((j) => {
    const act = (text, msg) => el('button', { type: 'button', textContent: text, onclick: () => port.postMessage(msg) });
    const note = el('p'), row = el('div', { className: 'row' }, note);
    const li = el('li', {}, el('div', { className: 'name', textContent: j.file || j.title }));
    if (j.status === 'running') {
      const bar = el('progress', { max: 1 });
      bar.setAttribute('aria-label', 'Download progress');
      if (j.total) bar.value = Math.min(1, j.got / j.total);
      li.append(bar);
      note.className = 'soft';
      note.textContent = j.got ? `${j.total ? `${Math.round(Math.min(1, j.got / j.total) * 100)}% of ${size(j.total)}` : size(j.got)}, ${size(j.speed)}/s` : `${j.stage}…`;
      row.append(act('Cancel', { cmd: 'cancel', id: j.id }));
    } else {
      note.className = j.status === 'done' && !j.warning ? 'good' : j.status === 'cancelled' ? 'soft' : 'bad';
      note.textContent = j.status === 'done' ? j.warning || 'Saved to Downloads' : j.status === 'cancelled' ? 'Cancelled' : j.error;
      if (j.status === 'done') row.append(act('Show file', { cmd: 'reveal', path: j.path }));
      row.append(act('Clear', { cmd: 'clear', id: j.id }));
    }
    li.append(row);
    return li;
  }));
}

port.onMessage.addListener((m) => {
  if (m.type === 'jobs') showJobs(m.jobs);
  if (m.type === 'inspect' && m.req === req) {
    if (m.video) return showVideo(m.video);
    $('status').className = 'bad';
    $('status').textContent = m.error;
  }
});

(async () => {
  const forced = Number(new URLSearchParams(location.search).get('tab')); // lets a test open this as a page
  tab = forced ? await chrome.tabs.get(forced) : (await chrome.tabs.query({ active: true, currentWindow: true }))[0];
  if (!/^https?:/.test(tab?.url || '')) { $('status').textContent = 'Open a page with a video first.'; return; }
  const key = `tab${tab.id}`;
  const found = (await chrome.storage.session.get(key))[key] || { media: [], subs: [] };
  pageSubs = found.subs;
  look([{ url: tab.url, page: true }, ...found.media]);
})();
