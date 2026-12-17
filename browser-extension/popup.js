let activeTab = null;

async function refresh() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  activeTab = tab || null;

  chrome.runtime.sendMessage(
    { type: "GET_STATUS", tabId: activeTab?.id },
    (res) => {
      if (!res) return;

      const dot = document.getElementById("statusDot");
      const statusText = document.getElementById("statusText");
      if (res.connected) {
        dot.className = "status-dot online";
        statusText.textContent =
          res.transport === "native"
            ? "Bağlı (Native Host)"
            : "Bağlı (Yerel HTTP Köprüsü)";
      } else {
        dot.className = "status-dot offline";
        statusText.textContent = "VeloDM kapalı veya erişilemiyor";
      }

      document.getElementById("captureToggle").checked = Boolean(
        res.config?.captureEnabled
      );
      document.getElementById("bridgePort").value = res.config?.bridgePort || 17842;
      document.getElementById("bridgeToken").value = res.config?.bridgeToken || "";

      renderExcluded(res.config?.excludedSites || []);
      renderMedia(res.media || []);
    }
  );
}

function renderExcluded(sites) {
  const list = document.getElementById("excludedList");
  list.innerHTML = "";
  if (sites.length === 0) {
    list.innerHTML = `<div class="empty">Hariç tutulan site yok.</div>`;
    return;
  }
  for (const host of sites) {
    const chip = document.createElement("div");
    chip.className = "chip";
    chip.innerHTML = `<span>${host}</span><button type="button" title="Kaldır">&times;</button>`;
    chip.querySelector("button").addEventListener("click", () => {
      chrome.runtime.sendMessage({ type: "REMOVE_EXCLUDED_SITE", host }, refresh);
    });
    list.appendChild(chip);
  }
}

function renderMedia(items) {
  document.getElementById("mediaCount").textContent = String(items.length);
  const container = document.getElementById("mediaList");
  container.innerHTML = "";
  if (items.length === 0) {
    container.innerHTML = `<div class="empty">Bu sayfada henüz video akışı yakalanmadı.</div>`;
    return;
  }
  for (const item of items) {
    const row = document.createElement("div");
    row.className = "media-item";
    row.innerHTML = `
      <div>
        <div class="media-name" title="${item.url}">${item.label}</div>
        <div class="media-meta">${item.type}${item.size > 0 ? " • " + (item.size / (1024 * 1024)).toFixed(1) + " MB" : ""}</div>
      </div>
      <button type="button" class="btn-accent">İndir</button>
    `;
    row.querySelector("button").addEventListener("click", () => {
      chrome.runtime.sendMessage({
        type: "DOWNLOAD_MEDIA",
        url: item.url,
        title: activeTab?.title || item.label,
        referer: item.referer || activeTab?.url || null,
        origin: item.origin || null,
        userAgent: item.userAgent || null,
        asMediaTool: item.isStream
      });
    });
    container.appendChild(row);
  }
}

document.getElementById("captureToggle").addEventListener("change", (e) => {
  chrome.runtime.sendMessage(
    { type: "TOGGLE_CAPTURE", enabled: e.target.checked },
    refresh
  );
});

document.getElementById("excludeCurrentBtn").addEventListener("click", () => {
  if (!activeTab?.url) return;
  try {
    const host = new URL(activeTab.url).hostname;
    chrome.runtime.sendMessage({ type: "ADD_EXCLUDED_SITE", host }, refresh);
  } catch {
    // ignore non-http tabs
  }
});

document.getElementById("openPageMediaBtn").addEventListener("click", () => {
  if (!activeTab?.url) return;
  chrome.runtime.sendMessage({
    type: "DOWNLOAD_MEDIA",
    url: activeTab.url,
    title: activeTab.title || null,
    referer: activeTab.url,
    asMediaTool: true
  });
});

document.getElementById("saveBridgeBtn").addEventListener("click", () => {
  const bridgePort = Number(document.getElementById("bridgePort").value) || 17842;
  const bridgeToken = document.getElementById("bridgeToken").value.trim();
  chrome.runtime.sendMessage(
    { type: "UPDATE_BRIDGE", bridgePort, bridgeToken },
    refresh
  );
});

refresh();
