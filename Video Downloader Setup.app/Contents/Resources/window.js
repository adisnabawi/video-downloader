// Shows window.html in a window, and runs install.sh, update.sh and uninstall.sh for it.
ObjC.import('Cocoa');
ObjC.import('WebKit');

const BROWSERS = { Chrome: 'Google/Chrome', Edge: 'Microsoft Edge', Brave: 'BraveSoftware/Brave-Browser', Arc: 'Arc/User Data', Chromium: 'Chromium' };
const HOST = 'my.adis.video_downloader.json';
const files = $.NSFileManager.defaultManager;
const home = ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey('HOME'));
const support = `${home}/Library/Application Support`;
const dir = `${support}/Video Downloader`;
const log = `${home}/Library/Logs/Video Downloader Setup.log`;
let contents, project, win, web, task = null, working = null;

const exists = (path) => files.fileExistsAtPath(path);
const read = (path) => ObjC.unwrap($.NSString.stringWithContentsOfFileEncodingError(path, $.NSUTF8StringEncoding, null)) || '';
const lines = (path) => [...new Set(read(path).split('\n').filter(Boolean))];
// JavaScript for Automation can't pass "no callback" directly, but it can this way.
const inPage = (code) => web.performSelectorWithObjectWithObject('evaluateJavaScript:completionHandler:', $(code), $());
const call = (name, value) => inPage(`${name}(${JSON.stringify(value)})`);
const openUrl = (url) => $.NSWorkspace.sharedWorkspace.openURL($.NSURL.URLWithString(url));

function output(program, args) {
  const t = $.NSTask.alloc.init;
  const pipe = $.NSPipe.pipe;
  t.launchPath = program;
  t.arguments = args;
  t.standardOutput = pipe;
  t.standardError = $.NSFileHandle.fileHandleWithNullDevice;
  t.launch;
  const data = pipe.fileHandleForReading.readDataToEndOfFile;
  return ObjC.unwrap($.NSString.alloc.initWithDataEncoding(data, $.NSUTF8StringEncoding)).trim();
}

function state() {
  const tool = (name) => ['/opt/homebrew/bin', '/usr/local/bin'].some((d) => files.isExecutableFileAtPath(`${d}/${name}`));
  const names = Object.keys(BROWSERS);
  const program = `${dir}/video-downloader`;
  const installed = files.isExecutableFileAtPath(program);
  return {
    installed,
    version: installed ? output(program, ['--version']) : '',
    ready: exists(`${project}/bin/video-downloader`), // a release, so there is nothing to build
    ytdlp: tool('yt-dlp'),
    ffmpeg: tool('ffmpeg') && tool('ffprobe'),
    found: names.filter((n) => exists(`${support}/${BROWSERS[n]}`)),
    connected: names.filter((n) => exists(`${support}/${BROWSERS[n]}/NativeMessagingHosts/${HOST}`)),
    added: lines(`${dir}/homebrew.txt`), // tools that install.sh installed
  };
}

function start(kind, args) {
  if (task) return;
  files.createDirectoryAtPathWithIntermediateDirectoriesAttributesError(`${home}/Library/Logs`, true, $(), null);
  files.createFileAtPathContentsAttributes(log, $.NSData.data, $());
  const out = $.NSFileHandle.fileHandleForWritingAtPath(log);
  task = $.NSTask.alloc.init;
  task.launchPath = '/bin/sh';
  task.arguments = args;
  task.standardInput = $.NSFileHandle.fileHandleWithNullDevice;
  task.standardOutput = out;
  task.standardError = out;
  working = kind;
  task.launch;
  call('show', { screen: 'working', kind });
}

// Runs every half second.
function tick() {
  if (!task) return;
  const text = read(log);
  if (task.running) return call('progress', text);
  const ok = task.terminationStatus === 0;
  const kind = working;
  task = working = null;
  if (ok && kind === 'uninstall') {
    const kept = [...text.matchAll(/^Kept (.*)\.$/gm)].map((m) => m[1]);
    files.removeItemAtPathError(log, null);
    return call('show', { screen: 'removed', kept });
  }
  if (ok && kind === 'update') {
    const skipped = [...text.matchAll(/^Skipped .*$/gm)].map((m) => m[0]);
    return call('show', { screen: 'updated', skipped });
  }
  if (ok) return call('show', { screen: 'done', ...state() });
  if (/^Apple's command line tools are missing/m.test(text)) {
    $.NSTask.launchedTaskWithLaunchPathArguments('/usr/bin/xcode-select', ['--install']);
  }
  call('show', { screen: 'failed', kind, log: text });
}

const actions = {
  ready: () => call('show', exists(`${project}/install.sh`) && exists(`${project}/uninstall.sh`) ? { screen: 'home', ...state() } : { screen: 'moved' }),
  install: () => start('install', [`${project}/install.sh`]),
  update: () => start('update', [`${project}/update.sh`]),
  uninstall: (m) => start('uninstall', [`${project}/uninstall.sh`, ...(m.tools ? ['--tools'] : [])]),
  folder: () => $.NSWorkspace.sharedWorkspace.selectFileInFileViewerRootedAtPath(`${project}/extension`, ''),
  brew: () => openUrl('https://brew.sh'),
  rust: () => openUrl('https://rustup.rs'),
  copy: () => {
    $.NSPasteboard.generalPasteboard.clearContents;
    $.NSPasteboard.generalPasteboard.setStringForType('chrome://extensions', $.NSPasteboardTypeString);
  },
  close: () => win.performClose(null),
  // The window is always as tall as its page.
  size: (m) => {
    const old = win.frame;
    const height = Math.min(Math.max(m.height, 200), 800);
    if (Math.abs(old.size.height - height) < 1) return;
    win.setFrameDisplayAnimate($.NSMakeRect(old.origin.x, old.origin.y + old.size.height - height, old.size.width, height), true, false);
  },
};

ObjC.registerSubclass({
  name: 'SetupDelegate',
  methods: {
    'userContentController:didReceiveScriptMessage:': {
      types: ['void', ['id', 'id']],
      implementation: (_, message) => {
        const m = JSON.parse(ObjC.unwrap(message.body));
        if (Object.hasOwn(actions, m.do)) actions[m.do](m);
      },
    },
    'tick:': { types: ['void', ['id']], implementation: tick },
    // Stopping halfway could leave Homebrew in a mess.
    'windowShouldClose:': {
      types: ['bool', ['id']],
      implementation: () => {
        if (task) call('stay', null);
        return !task;
      },
    },
    'applicationShouldTerminate:': {
      types: ['unsigned long long', ['id']],
      implementation: () => {
        if (task) call('stay', null);
        return task ? 0 : 1;
      },
    },
    'applicationShouldTerminateAfterLastWindowClosed:': { types: ['bool', ['id']], implementation: () => true },
  },
});

function menu() {
  const bar = $.NSMenu.alloc.init;
  const add = (title, items) => {
    const top = $.NSMenuItem.alloc.init;
    const sub = $.NSMenu.alloc.initWithTitle(title);
    items.forEach(([text, action, key]) => sub.addItemWithTitleActionKeyEquivalent(text, action, key));
    top.submenu = sub;
    bar.addItem(top);
  };
  add('Video Downloader Setup', [['Quit Video Downloader Setup', 'terminate:', 'q']]);
  add('Edit', [['Copy', 'copy:', 'c'], ['Select All', 'selectAll:', 'a']]);
  add('Window', [['Minimize', 'performMiniaturize:', 'm'], ['Close', 'performClose:', 'w']]);
  return bar;
}

// osascript starts here.
function run(argv) {
  contents = argv[0];
  project = ObjC.unwrap($(`${contents}/../..`).stringByStandardizingPath);
  const app = $.NSApplication.sharedApplication;
  const delegate = $.SetupDelegate.alloc.init;
  app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
  app.applicationIconImage = $.NSImage.alloc.initWithContentsOfFile(`${contents}/Resources/icon.icns`);
  app.delegate = delegate;
  app.mainMenu = menu();

  const config = $.WKWebViewConfiguration.alloc.init;
  config.userContentController.addScriptMessageHandlerName(delegate, 'setup');
  const size = $.NSMakeRect(0, 0, 460, 480);
  const style = $.NSWindowStyleMaskTitled | $.NSWindowStyleMaskClosable | $.NSWindowStyleMaskMiniaturizable | $.NSWindowStyleMaskFullSizeContentView;
  win = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(size, style, $.NSBackingStoreBuffered, false);
  win.title = 'Video Downloader Setup';
  win.titleVisibility = $.NSWindowTitleHidden;
  win.titlebarAppearsTransparent = true;
  win.releasedWhenClosed = false;
  win.delegate = delegate;
  web = $.WKWebView.alloc.initWithFrameConfiguration(size, config);
  web.autoresizingMask = $.NSViewWidthSizable | $.NSViewHeightSizable;
  win.contentView = web;
  const page = $.NSURL.fileURLWithPath(`${contents}/Resources/window.html`);
  web.loadFileURLAllowingReadAccessToURL(page, page.URLByDeletingLastPathComponent);
  win.center;
  win.makeKeyAndOrderFront(null);
  app.activateIgnoringOtherApps(true);
  $.NSTimer.scheduledTimerWithTimeIntervalTargetSelectorUserInfoRepeats(0.5, delegate, 'tick:', null, true);
  app.run;
}
