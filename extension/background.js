// Notices the media a page loads, and passes requests to the Rust program.
const HOST = 'my.adis.video_downloader';
const MEDIA = /^(video|audio)\/(?!mp2t|iso\.segment)|mpegurl|dash\+xml/i;
const STREAM_EXT = /\.(m3u8|mpd|mp4|webm|mov|m4v)$/i;
const PIECE = /\.(ts|m4s|cmfv|cmfa|aac|m4a)$/i;
const SUB = /\.(vtt|srt)$/i;

// ---- What each tab has loaded ----
// Kept in session storage because Chrome may restart this worker at any time.
let chain = Promise.resolve();
const change = (tabId, fn) => (chain = chain.then(async () => {
  const key = `tab${tabId}`;
  const found = (await chrome.storage.session.get(key))[key] || { media: [], subs: [] };
  if (fn(found) === false) return;
  await chrome.storage.session.set({ [key]: found });
  const n = found.media.length;
  await chrome.action.setBadgeText({ tabId, text: n ? String(n) : '' }).catch(() => {});
}).catch(console.error));

const sent = new Map(); // requestId -> the headers the page's player used
chrome.webRequest.onSendHeaders.addListener((d) => {
  const get = (n) => d.requestHeaders?.find((h) => h.name.toLowerCase() === n)?.value;
  sent.set(d.requestId, { referer: get('referer'), origin: get('origin') });
  if (sent.size > 500) sent.delete(sent.keys().next().value);
}, { urls: ['http://*/*', 'https://*/*'], types: ['media', 'xmlhttprequest', 'other'] }, ['requestHeaders', 'extraHeaders']);

chrome.webRequest.onHeadersReceived.addListener((d) => {
  if (d.tabId < 0 || d.statusCode >= 300) return;
  const get = (n) => d.responseHeaders?.find((h) => h.name.toLowerCase() === n)?.value || '';
  const path = new URL(d.url).pathname;
  const headers = sent.get(d.requestId) || {};
  const entry = { url: d.url, referer: headers.referer, origin: headers.origin?.startsWith('http') ? headers.origin : undefined };
  if (SUB.test(path) || /text\/vtt/i.test(get('content-type'))) {
    return void change(d.tabId, (f) => {
      if (f.subs.length >= 8 || f.subs.some((s) => s.url === d.url)) return false;
      f.subs.push(entry);
    });
  }
  if (PIECE.test(path) || !(MEDIA.test(get('content-type')) || STREAM_EXT.test(path))) return;
  const playlist = /mpegurl|dash\+xml/i.test(get('content-type')) || /\.(m3u8|mpd)$/i.test(path);
  const total = Number(get('content-range').split('/')[1] || get('content-length'));
  if (!playlist && total && total < 300_000) return; // interface sounds, tiny previews
  change(d.tabId, (f) => {
    if (f.media.some((m) => m.url === d.url)) return false;
    // A master playlist loads before its variants, so the first playlist is the one to keep on top.
    if (playlist) f.media.splice(f.media.filter((m) => m.playlist).length, 0, { ...entry, playlist });
    else f.media.push(entry);
    f.media.length = Math.min(f.media.length, 7);
  });
}, { urls: ['http://*/*', 'https://*/*'], types: ['media', 'xmlhttprequest', 'other'] }, ['responseHeaders']);

chrome.webRequest.onBeforeRequest.addListener((d) => {
  change(d.tabId, (f) => { f.media = []; f.subs = []; });
}, { urls: ['http://*/*', 'https://*/*'], types: ['main_frame'] });
chrome.tabs.onRemoved.addListener((id) => chrome.storage.session.remove(`tab${id}`));

// ---- The Rust program ----
let native = null;
let jobs = null; // newest first
const popups = new Set();
const waiting = new Map(); // inspect request -> popup port

const loadJobs = async () => (jobs ??= (await chrome.storage.session.get('jobs')).jobs?.map((j) =>
  j.status === 'running' ? { ...j, status: 'failed', error: 'The browser stopped this download.' } : j) || []);
const publish = () => {
  chrome.storage.session.set({ jobs });
  popups.forEach((p) => p.postMessage({ type: 'jobs', jobs }));
};
const busy = () => jobs?.some((j) => j.status === 'running');
const release = () => { if (native && !popups.size && !busy()) { native.disconnect(); native = null; } };

function connect() {
  if (native) return native;
  native = chrome.runtime.connectNative(HOST);
  native.onMessage.addListener((m) => {
    if (m.type === 'inspect') {
      waiting.get(m.req)?.postMessage(m);
      waiting.delete(m.req);
    } else if (m.type === 'job') {
      const j = jobs.find((x) => x.id === m.id);
      if (!j) return;
      const { type, ...rest } = m;
      Object.assign(j, rest);
      publish();
      release();
    }
  });
  native.onDisconnect.addListener(() => {
    const why = chrome.runtime.lastError?.message || '';
    native = null;
    const missing = /not found|forbidden/i.test(why);
    const error = missing ? 'The helper program is not installed yet. Run the installer from the README, then restart the browser.' : 'The helper program stopped. Try again.';
    waiting.forEach((p, req) => p.postMessage({ type: 'inspect', req, error }));
    waiting.clear();
    jobs?.forEach((j) => { if (j.status === 'running') Object.assign(j, { status: 'failed', error }); });
    if (jobs) publish();
  });
  return native;
}

chrome.runtime.onConnect.addListener(async (port) => {
  if (port.name !== 'popup' || port.sender?.id !== chrome.runtime.id) return;
  popups.add(port);
  port.onDisconnect.addListener(() => {
    popups.delete(port);
    waiting.forEach((p, req) => p === port && waiting.delete(req));
    release();
  });
  port.onMessage.addListener(async (m) => {
    await loadJobs();
    if (m.cmd === 'inspect') {
      waiting.set(m.req, port);
      connect().postMessage(m);
    } else if (m.cmd === 'download') {
      const job = { id: crypto.randomUUID(), title: m.title, status: 'running', stage: 'Starting', got: 0, total: null, speed: 0 };
      jobs.unshift(job);
      jobs.length = Math.min(jobs.length, 30);
      publish();
      connect().postMessage({ ...m, id: job.id });
    } else if (m.cmd === 'clear') {
      jobs = jobs.filter((j) => j.id !== m.id);
      publish();
    } else if (m.cmd === 'cancel' || m.cmd === 'reveal') {
      connect().postMessage(m);
    }
  });
  await loadJobs();
  port.postMessage({ type: 'jobs', jobs });
});

// The Download button shown over videos.
chrome.runtime.onMessage.addListener((m, sender) => {
  if (m === 'open' && sender.tab) chrome.action.openPopup({ windowId: sender.tab.windowId }).catch(() => {});
});
