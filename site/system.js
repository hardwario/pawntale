// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later
// Which computer is this? Runs before the first picture, so that the right button is there from the beginning.
(() => {
  const ua = navigator.userAgent;
  const name = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '';
  const root = document.documentElement;
  let system = 'other';
  // An iPad says that it is a Mac, but no Mac has a touch screen.
  if (/android|iphone|ipad|ipod|mobile/i.test(ua) || (/mac/i.test(name) && navigator.maxTouchPoints > 1)) system = 'phone';
  else if (/win/i.test(name) || /windows nt/i.test(ua)) system = 'windows';
  else if (/mac/i.test(name) || /mac os x/i.test(ua)) system = 'mac';
  else if (/cros/i.test(ua)) system = 'other';
  else if (/linux/i.test(name + ua)) system = /aarch64|arm/i.test(name + ua) ? 'linux-arm' : 'linux';
  root.dataset.system = system;
  // Chrome on Linux always says x86_64, unless somebody asks.
  if (system === 'linux' && navigator.userAgentData && navigator.userAgentData.getHighEntropyValues) {
    navigator.userAgentData.getHighEntropyValues(['architecture']).then((more) => {
      if (more.architecture === 'arm') root.dataset.system = 'linux-arm';
    }).catch(() => {});
  }
})();
