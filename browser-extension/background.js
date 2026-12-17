const NATIVE_HOST_NAME = "com.velodm.native";

const DEFAULT_CONFIG = {
  captureEnabled: true,
  minSizeBytes: 1024 * 1024, // 1 MB
  bridgePort: 17842,
  bridgeToken: "",
  excludedSites: [],
  interceptExtensions: [
    "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso",
    "exe", "msi", "msix", "dmg", "deb", "rpm", "apk",
    "mp4", "mkv", "webm", "avi", "mov", "flv",
    "mp3", "flac", "wav", "m4a", "ogg",
    "pdf", "epub"
  ]
};

// tabId -> Map<url, MediaItem>
const tabMediaMap = new Map();
// requestId -> { referer, origin, userAgent }
const requestHeadersMap = new Map();

async function getConfig() {
  const stored = await chrome.storage.local.get(Object.keys(DEFAULT_CONFIG));
  return { ...DEFAULT_CONFIG, ...stored };
}

async function getCookiesHeader(url) {
  try {
    const cookies = await chrome.cookies.getAll({ url });
    if (!cookies || cookies.length === 0) return null;
    return cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  } catch {
    return null;
  }
}

function getHostname(url) {
  try {
    return new URL(url).hostname.toLowerCase();
  } catch {
    return "";
  }
}

function getExtension(url, filename) {
  const source = filename || url.split("?")[0];
  const parts = source.split(".");
  if (parts.length < 2) return "";
  return parts[parts.length - 1].toLowerCase().trim();
}

function sendNative(action, payload) {
  return new Promise((resolve) => {
    try {
      chrome.runtime.sendNativeMessage(
        NATIVE_HOST_NAME,
        { action, payload },
        (response) => {
          if (chrome.runtime.lastError || !response) {
            resolve({ ok: false, error: chrome.runtime.lastError?.message || "Native host unavailable" });
          } else {
            resolve(response);
          }
        }
      );
    } catch (err) {
      resolve({ ok: false, error: String(err) });
    }
  });
}

async function sendToVeloDM(action, payload) {
  // 1. Try Native Messaging Host first
  const nativeRes = await sendNative(action, payload);
  if (nativeRes && nativeRes.ok) {
    return { ok: true, transport: "native", data: nativeRes };
  }

  // 2. Fallback to token-authenticated localhost HTTP bridge
  const cfg = await getConfig();
  const base = `http://127.0.0.1:${cfg.bridgePort}`;

  try {
    if (action === "ping") {
      const r = await fetch(`${base}/health`, { method: "GET" });
      if (!r.ok) return { ok: false, transport: "none" };
      const data = await r.json();
      return { ok: true, transport: "http", data };
    }

    const endpoint = action === "media" ? "/api/media" : "/api/download";
    const headers = { "Content-Type": "application/json" };
    if (cfg.bridgeToken) {
      headers["X-VeloDM-Token"] = cfg.bridgeToken;
    }
    const r = await fetch(`${base}${endpoint}`, {
      method: "POST",
      headers,
      body: JSON.stringify(payload)
    });
    const data = await r.json().catch(() => ({}));
    return { ok: r.ok, transport: "http", data };
  } catch (err) {
    return { ok: false, transport: "none", error: String(err) };
  }
}

// =========================================================================
// 1. Automatic Download Interception (chrome.downloads.onCreated)
// =========================================================================
chrome.downloads.onCreated.addListener(async (item) => {
  const url = item.finalUrl || item.url;
  if (!url || (!url.startsWith("http://") && !url.startsWith("https://"))) {
    return;
  }

  const cfg = await getConfig();
  if (!cfg.captureEnabled) return;

  const host = getHostname(url);
  const refHost = getHostname(item.referrer || "");
  if (
    cfg.excludedSites.includes(host) ||
    (refHost && cfg.excludedSites.includes(refHost))
  ) {
    return;
  }

  const ext = getExtension(url, item.filename);
  const matchesExt = cfg.interceptExtensions.includes(ext);
  const matchesSize = item.fileSize > 0 && item.fileSize >= cfg.minSizeBytes;
  if (!matchesExt && !matchesSize) {
    return;
  }

  // Verify VeloDM is reachable before cancelling the browser download
  const ping = await sendToVeloDM("ping", {});
  if (!ping.ok) return;

  const cookie = await getCookiesHeader(url);
  const filename = item.filename ? item.filename.split(/[\\/]/).pop() : null;

  const res = await sendToVeloDM("download", {
    url,
    filename,
    referer: item.referrer || null,
    cookie,
    user_agent: navigator.userAgent,
    auto_start: false
  });

  if (res.ok) {
    try {
      await chrome.downloads.cancel(item.id);
      await chrome.downloads.erase({ id: item.id });
    } catch {
      // Ignore if download already finished
    }
  }
});

// =========================================================================
// 2. Context Menu ("VeloDM ile İndir")
// =========================================================================
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "velodm-download-link",
      title: "VeloDM ile İndir",
      contexts: ["link", "video", "audio", "image"]
    });
    chrome.contextMenus.create({
      id: "velodm-download-media-page",
      title: "VeloDM Medya İndirici ile Aç",
      contexts: ["page", "video"]
    });
  });
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "velodm-download-link") {
    const targetUrl = info.linkUrl || info.srcUrl;
    if (!targetUrl) return;
    const cookie = await getCookiesHeader(targetUrl);
    await sendToVeloDM("download", {
      url: targetUrl,
      referer: info.pageUrl || tab?.url || null,
      cookie,
      user_agent: navigator.userAgent,
      auto_start: false
    });
  } else if (info.menuItemId === "velodm-download-media-page") {
    const pageUrl = info.pageUrl || tab?.url;
    if (!pageUrl) return;
    const cookie = await getCookiesHeader(pageUrl);
    await sendToVeloDM("media", {
      url: pageUrl,
      title: tab?.title || null,
      referer: pageUrl,
      cookie,
      user_agent: navigator.userAgent
    });
  }
});

// =========================================================================
// 3. Video & Stream Sniffer (webRequest for .m3u8, .mpd, .mp4, .webm + disguised HLS)
//    Captures real per-request Referer & Origin headers for iframe players!
// =========================================================================
const MEDIA_URL_REGEX = /(\.(m3u8|mpd|mp4|webm)(\?.*)?$|\/(master|index|playlist)\.m3u8|\/hls\/.*\.m3u8)/i;

function classifyMedia(url, contentType) {
  const lower = url.toLowerCase();
  const ct = (contentType || "").toLowerCase();
  if (
    lower.includes(".m3u8") ||
    ct.includes("mpegurl") ||
    ct.includes("x-mpegurl") ||
    ct.includes("vnd.apple.mpegurl")
  ) {
    return { type: "HLS", ext: "m3u8", isStream: true };
  }
  if (lower.includes(".mpd") || ct.includes("dash+xml")) {
    return { type: "DASH", ext: "mpd", isStream: true };
  }
  if (lower.includes(".mp4") || ct.includes("video/mp4")) {
    return { type: "MP4", ext: "mp4", isStream: false };
  }
  if (lower.includes(".webm") || ct.includes("video/webm")) {
    return { type: "WEBM", ext: "webm", isStream: false };
  }
  return null;
}

const onBeforeSendHeadersSpec = ["requestHeaders"];
try {
  // Chrome requires "extraHeaders" to read Referer/Origin in onBeforeSendHeaders
  chrome.webRequest.onBeforeSendHeaders.addListener(
    (details) => {
      if (details.tabId < 0 || !details.requestHeaders) return;
      let referer = null;
      let origin = null;
      let userAgent = null;
      for (const h of details.requestHeaders) {
        const name = h.name.toLowerCase();
        if (name === "referer") referer = h.value;
        else if (name === "origin") origin = h.value;
        else if (name === "user-agent") userAgent = h.value;
      }
      if (referer || origin || userAgent) {
        requestHeadersMap.set(details.requestId, { referer, origin, userAgent });
        if (requestHeadersMap.size > 500) {
          const firstKey = requestHeadersMap.keys().next().value;
          requestHeadersMap.delete(firstKey);
        }
      }
    },
    { urls: ["<all_urls>"] },
    ["requestHeaders", "extraHeaders"]
  );
} catch {
  chrome.webRequest.onBeforeSendHeaders.addListener(
    (details) => {
      if (details.tabId < 0 || !details.requestHeaders) return;
      let referer = null;
      let origin = null;
      let userAgent = null;
      for (const h of details.requestHeaders) {
        const name = h.name.toLowerCase();
        if (name === "referer") referer = h.value;
        else if (name === "origin") origin = h.value;
        else if (name === "user-agent") userAgent = h.value;
      }
      if (referer || origin || userAgent) {
        requestHeadersMap.set(details.requestId, { referer, origin, userAgent });
      }
    },
    { urls: ["<all_urls>"] },
    onBeforeSendHeadersSpec
  );
}

chrome.webRequest.onCompleted.addListener(
  (details) => requestHeadersMap.delete(details.requestId),
  { urls: ["<all_urls>"] }
);

chrome.webRequest.onErrorOccurred.addListener(
  (details) => requestHeadersMap.delete(details.requestId),
  { urls: ["<all_urls>"] }
);

function recordMedia(tabId, mediaItem) {
  if (tabId < 0) return;
  if (!tabMediaMap.has(tabId)) {
    tabMediaMap.set(tabId, new Map());
  }
  const map = tabMediaMap.get(tabId);
  if (!map.has(mediaItem.url)) {
    map.set(mediaItem.url, mediaItem);
    // Update badge
    chrome.action.setBadgeText({ tabId, text: String(map.size) });
    chrome.action.setBadgeBackgroundColor({ tabId, color: "#3B82F6" });
    // Notify content scripts in tab (including iframes)
    chrome.tabs.sendMessage(tabId, {
      type: "VELODM_MEDIA_DETECTED",
      items: Array.from(map.values())
    }).catch(() => {});
  }
}

chrome.webRequest.onHeadersReceived.addListener(
  (details) => {
    if (details.tabId < 0) return;
    if (details.statusCode < 200 || details.statusCode >= 400) return;

    const ctHeader = details.responseHeaders?.find(
      (h) => h.name.toLowerCase() === "content-type"
    )?.value;
    const clHeader = details.responseHeaders?.find(
      (h) => h.name.toLowerCase() === "content-length"
    )?.value;

    const isUrlMatch = MEDIA_URL_REGEX.test(details.url);
    const mediaKind = classifyMedia(details.url, ctHeader);
    if (!mediaKind && !isUrlMatch) return;

    const size = clHeader ? parseInt(clHeader, 10) : 0;
    if (!mediaKind.isStream && size > 0 && size < 150 * 1024) {
      return;
    }

    const reqMeta = requestHeadersMap.get(details.requestId) || {};
    const urlObj = new URL(details.url);
    const shortName = urlObj.pathname.split("/").filter(Boolean).pop() || `video.${mediaKind.ext}`;

    recordMedia(details.tabId, {
      url: details.url,
      type: mediaKind.type,
      ext: mediaKind.ext,
      isStream: mediaKind.isStream,
      size: Number.isFinite(size) ? size : 0,
      label: shortName.slice(0, 48),
      referer: reqMeta.referer || details.initiator || null,
      origin: reqMeta.origin || details.initiator || null,
      userAgent: reqMeta.userAgent || null,
      timestamp: Date.now()
    });
  },
  { urls: ["<all_urls>"] },
  ["responseHeaders"]
);

chrome.tabs.onRemoved.addListener((tabId) => {
  tabMediaMap.delete(tabId);
});

chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if (changeInfo.status === "loading") {
    tabMediaMap.delete(tabId);
    chrome.action.setBadgeText({ tabId, text: "" });
  }
});

// =========================================================================
// 4. Popup & Content Script Message Handlers
// =========================================================================
chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  (async () => {
    switch (msg.type) {
      case "GET_STATUS": {
        const cfg = await getConfig();
        const ping = await sendToVeloDM("ping", {});
        const tabId = msg.tabId ?? sender.tab?.id;
        const media = tabId != null && tabMediaMap.has(tabId)
          ? Array.from(tabMediaMap.get(tabId).values())
          : [];
        sendResponse({
          connected: ping.ok,
          transport: ping.transport,
          config: cfg,
          media
        });
        break;
      }
      case "TOGGLE_CAPTURE": {
        await chrome.storage.local.set({ captureEnabled: Boolean(msg.enabled) });
        sendResponse({ ok: true });
        break;
      }
      case "UPDATE_BRIDGE": {
        await chrome.storage.local.set({
          bridgePort: Number(msg.bridgePort) || 17842,
          bridgeToken: String(msg.bridgeToken || "").trim()
        });
        sendResponse({ ok: true });
        break;
      }
      case "ADD_EXCLUDED_SITE": {
        const cfg = await getConfig();
        const host = String(msg.host || "").toLowerCase().trim();
        if (host && !cfg.excludedSites.includes(host)) {
          const next = [...cfg.excludedSites, host];
          await chrome.storage.local.set({ excludedSites: next });
        }
        sendResponse({ ok: true });
        break;
      }
      case "REMOVE_EXCLUDED_SITE": {
        const cfg = await getConfig();
        const next = cfg.excludedSites.filter((h) => h !== msg.host);
        await chrome.storage.local.set({ excludedSites: next });
        sendResponse({ ok: true });
        break;
      }
      case "DOWNLOAD_MEDIA": {
        const cookie = await getCookiesHeader(msg.url);
        const customHeaders = {};
        if (msg.origin) {
          customHeaders["Origin"] = msg.origin;
        }
        const res = await sendToVeloDM(msg.asMediaTool ? "media" : "download", {
          url: msg.url,
          title: msg.title || null,
          filename: msg.filename || null,
          referer: msg.referer || sender.tab?.url || null,
          cookie,
          user_agent: msg.userAgent || navigator.userAgent,
          custom_headers: customHeaders,
          auto_start: false
        });
        sendResponse(res);
        break;
      }
      case "GET_TAB_MEDIA": {
        const tabId = sender.tab?.id;
        const media = tabId != null && tabMediaMap.has(tabId)
          ? Array.from(tabMediaMap.get(tabId).values())
          : [];
        sendResponse({ media });
        break;
      }
      default:
        sendResponse({ ok: false, error: "Unknown message type" });
    }
  })();
  return true;
});
