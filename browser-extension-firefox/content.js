(() => {
  const api = typeof browser !== "undefined" ? browser : chrome;

  let detectedStreams = [];
  let overlayRoot = null;
  let menuEl = null;
  let activeVideo = null;

  function sendMsg(payload) {
    try {
      return Promise.resolve(api.runtime.sendMessage(payload)).catch(() => null);
    } catch {
      return Promise.resolve(null);
    }
  }

  function formatSize(bytes) {
    if (!bytes || bytes <= 0) return "";
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function ensureOverlay() {
    if (overlayRoot) return overlayRoot;
    overlayRoot = document.createElement("div");
    overlayRoot.className = "velodm-overlay-root";
    overlayRoot.style.display = "none";

    const btn = document.createElement("button");
    btn.className = "velodm-pill-btn";
    btn.type = "button";
    btn.innerHTML = `<span class="velodm-pill-dot"></span><span>VeloDM ile İndir</span>`;

    menuEl = document.createElement("div");
    menuEl.className = "velodm-menu";

    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      renderMenuItems();
      menuEl.classList.toggle("open");
    });

    document.addEventListener("click", () => {
      if (menuEl) menuEl.classList.remove("open");
    });

    overlayRoot.appendChild(btn);
    overlayRoot.appendChild(menuEl);
    document.documentElement.appendChild(overlayRoot);
    return overlayRoot;
  }

  function renderMenuItems() {
    if (!menuEl) return;
    menuEl.innerHTML = "";

    const isIframe = window !== window.top;

    // 1. Sniffed streams (.m3u8, .mpd, .mp4, .webm) FIRST — with their real captured Referer & Origin!
    for (const stream of detectedStreams.slice(0, 8)) {
      const item = document.createElement("button");
      item.type = "button";
      item.className = "velodm-menu-item";
      const sizeStr = formatSize(stream.size);
      item.innerHTML = `
        <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:190px;" title="${stream.url}">
          ${stream.label}${sizeStr ? " (" + sizeStr + ")" : ""}
        </span>
        <span class="velodm-badge">${stream.type}</span>
      `;
      item.addEventListener("click", (e) => {
        e.stopPropagation();
        sendMsg({
          type: "DOWNLOAD_MEDIA",
          url: stream.url,
          title: document.title || "video",
          referer: stream.referer || window.location.href,
          origin: stream.origin || window.location.origin,
          userAgent: stream.userAgent || navigator.userAgent,
          asMediaTool: stream.isStream
        });
        menuEl.classList.remove("open");
      });
      menuEl.appendChild(item);
    }

    // 2. Direct <video> src if present and not already listed
    if (activeVideo && activeVideo.currentSrc && activeVideo.currentSrc.startsWith("http")) {
      const srcUrl = activeVideo.currentSrc;
      if (!detectedStreams.some((s) => s.url === srcUrl)) {
        const directBtn = document.createElement("button");
        directBtn.type = "button";
        directBtn.className = "velodm-menu-item";
        directBtn.innerHTML = `
          <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">Doğrudan Video Akışı</span>
          <span class="velodm-badge">VIDEO</span>
        `;
        directBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          sendMsg({
            type: "DOWNLOAD_MEDIA",
            url: srcUrl,
            title: document.title || "video",
            referer: window.location.href,
            origin: window.location.origin,
            asMediaTool: false
          });
          menuEl.classList.remove("open");
        });
        menuEl.appendChild(directBtn);
      }
    }

    // 3. yt-dlp full page option (especially useful for YouTube / Vimeo on top frame)
    if (!isIframe || detectedStreams.length === 0) {
      const pageItem = document.createElement("button");
      pageItem.type = "button";
      pageItem.className = "velodm-menu-item";
      pageItem.innerHTML = `
        <span>Kalite Seç (4K / 1080p / MP3)</span>
        <span class="velodm-badge">yt-dlp</span>
      `;
      pageItem.addEventListener("click", (e) => {
        e.stopPropagation();
        sendMsg({
          type: "DOWNLOAD_MEDIA",
          url: window.location.href,
          title: document.title,
          referer: window.location.href,
          origin: window.location.origin,
          asMediaTool: true
        });
        menuEl.classList.remove("open");
      });
      menuEl.appendChild(pageItem);
    }
  }

  function positionOverlayOnVideo(video) {
    const rect = video.getBoundingClientRect();
    if (rect.width < 220 || rect.height < 140 || rect.bottom < 0 || rect.top > window.innerHeight) {
      if (overlayRoot && activeVideo === video) {
        overlayRoot.style.display = "none";
      }
      return;
    }
    const root = ensureOverlay();
    activeVideo = video;
    root.style.display = "block";
    root.style.top = `${Math.max(8, rect.top + 10)}px`;
    root.style.right = `${Math.max(8, window.innerWidth - rect.right + 10)}px`;
  }

  function findPrimaryVideo() {
    const videos = Array.from(document.querySelectorAll("video"));
    let best = null;
    let bestArea = 0;
    for (const v of videos) {
      const r = v.getBoundingClientRect();
      const area = r.width * r.height;
      if (r.width >= 220 && r.height >= 140 && area > bestArea) {
        best = v;
        bestArea = area;
      }
    }
    return best;
  }

  function refreshOverlay() {
    const v = findPrimaryVideo();
    if (v) {
      positionOverlayOnVideo(v);
    } else if (overlayRoot) {
      overlayRoot.style.display = "none";
    }
  }

  api.runtime.onMessage.addListener((msg) => {
    if (msg && msg.type === "VELODM_MEDIA_DETECTED") {
      detectedStreams = msg.items || [];
      refreshOverlay();
    }
  });

  sendMsg({ type: "GET_TAB_MEDIA" }).then((res) => {
    if (res?.media) {
      detectedStreams = res.media;
    }
    refreshOverlay();
  });

  const observer = new MutationObserver(() => refreshOverlay());
  observer.observe(document.documentElement, { childList: true, subtree: true });
  window.addEventListener("scroll", refreshOverlay, { passive: true });
  window.addEventListener("resize", refreshOverlay, { passive: true });
})();
