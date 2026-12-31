// Shows a small Download button when the pointer is over a video.
(() => {
  // Dark glass, so it stays readable on any picture and turns blue only when pointed at.
  const CSS = `
    button {
      display: flex; align-items: center; gap: 8px; height: 36px; margin: 0; padding: 0 14px 0 10px;
      font: 600 13px/1 system-ui, sans-serif; color: #fff; white-space: nowrap; cursor: pointer;
      background: #11161dc7; border: 1px solid #ffffff2e; border-radius: 10px; box-shadow: 0 2px 10px #0005;
      -webkit-backdrop-filter: blur(12px) saturate(1.4); backdrop-filter: blur(12px) saturate(1.4);
      visibility: hidden; opacity: 0; transform: translateY(-4px); pointer-events: auto;
      transition: opacity .15s, transform .15s, visibility .15s, background-color .15s, border-color .15s;
    }
    button.on { visibility: visible; opacity: 1; transform: none; }
    button:hover, button:focus-visible { background: #1f62d6; border-color: #ffffff59; }
    button:active { background: #184fb0; transform: scale(.97); }
    button:focus-visible { outline: 2px solid #fff; outline-offset: 2px; }
    button.small { width: 36px; padding: 0; justify-content: center; }
    button.small span { display: none; }
    svg { width: 20px; height: 20px; flex: none; }
    @media (prefers-reduced-motion: reduce) { button { transition: none; transform: none !important; } }
    @media (forced-colors: active) { button { border-color: ButtonText; } }
  `;
  // The logo's play-button-turned-down on its progress bar, without the blue tile.
  const LOGO = [
    { d: 'M39 32h50L64 70z', fill: '#fff', stroke: '#fff', 'stroke-width': 13, 'stroke-linejoin': 'round' },
    { d: 'M29 99h70', stroke: '#fff', 'stroke-opacity': 0.45, 'stroke-width': 11, 'stroke-linecap': 'round' },
    { d: 'M29 99h41', stroke: '#fff', 'stroke-width': 11, 'stroke-linecap': 'round' },
  ];
  // Built node by node because sites such as YouTube can block innerHTML.
  const svg = (tag, attrs) => {
    const e = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  };

  let host, button, timer;
  const hide = () => { clearTimeout(timer); button?.classList.remove('on'); };
  const hideSoon = () => { clearTimeout(timer); timer = setTimeout(hide, 2000); };
  const make = () => {
    host = document.createElement('div');
    host.style.cssText = 'all:initial;position:fixed;z-index:2147483647;pointer-events:none';
    const root = host.attachShadow({ mode: 'closed' }); // the page can't restyle or read it
    const sheet = new CSSStyleSheet(); // unlike a <style> tag, the page's security policy can't block it
    sheet.replaceSync(CSS);
    root.adoptedStyleSheets = [sheet];
    button = document.createElement('button');
    button.type = 'button';
    button.title = 'Download this video';
    button.setAttribute('aria-label', 'Download this video');
    const logo = svg('svg', { viewBox: '20 21 88 88', fill: 'none', 'aria-hidden': 'true' });
    logo.append(...LOGO.map((p) => svg('path', p)));
    const label = document.createElement('span');
    label.textContent = 'Download';
    button.append(logo, label);
    button.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.isTrusted) chrome.runtime.sendMessage('open').catch(() => {});
    });
    button.addEventListener('pointerleave', hideSoon);
    root.append(button);
  };
  addEventListener('pointermove', (e) => {
    if (host && e.composedPath().includes(host)) return clearTimeout(timer);
    // Players cover the video with controls, so look under the pointer.
    const v = document.elementsFromPoint(e.clientX, e.clientY).find((x) => x instanceof HTMLVideoElement);
    if (!v || v.offsetWidth < 200 || v.offsetHeight < 110) return;
    if (!host) make();
    if (!host.isConnected) document.documentElement.append(host);
    const r = v.getBoundingClientRect();
    host.style.left = `${Math.max(r.left, 0) + 12}px`;
    host.style.top = `${Math.max(r.top, 0) + 12}px`;
    button.classList.toggle('small', r.width < 360); // only the logo, to leave a small video visible
    button.offsetWidth; // lets the first showing fade in too
    button.classList.add('on');
    hideSoon();
  }, { passive: true, capture: true });
  // The button is fixed to the window, so it would drift off its video.
  addEventListener('scroll', hide, { passive: true, capture: true });
})();
