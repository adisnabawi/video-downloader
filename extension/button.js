// Shows a small Download button when the pointer is over a video.
(() => {
  let host, video, hide;
  const make = () => {
    host = document.createElement('div');
    host.style.cssText = 'all:initial;position:fixed;z-index:2147483647;display:none';
    const root = host.attachShadow({ mode: 'closed' }); // the page can't restyle or read it
    const b = document.createElement('button');
    b.textContent = 'Download';
    b.style.cssText = 'font:600 13px system-ui;color:#fff;background:#1f62d6;border:0;border-radius:6px;padding:8px 14px;cursor:pointer;box-shadow:0 1px 4px #0006';
    b.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.isTrusted) chrome.runtime.sendMessage('open').catch(() => {});
    });
    root.append(b);
  };
  addEventListener('pointermove', (e) => {
    if (host && e.composedPath().includes(host)) return clearTimeout(hide);
    // Players cover the video with controls, so look under the pointer.
    const v = document.elementsFromPoint(e.clientX, e.clientY).find((x) => x instanceof HTMLVideoElement);
    if (!v || v.offsetWidth < 200 || v.offsetHeight < 110) return;
    if (!host) make();
    if (!host.isConnected) document.documentElement.append(host);
    video = v;
    const r = video.getBoundingClientRect();
    host.style.left = `${Math.max(r.left, 0) + 12}px`;
    host.style.top = `${Math.max(r.top, 0) + 12}px`;
    host.style.display = 'block';
    clearTimeout(hide);
    hide = setTimeout(() => { host.style.display = 'none'; }, 2000);
  }, { passive: true, capture: true });
})();
