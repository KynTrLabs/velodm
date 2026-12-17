<div align="center">

# ⚡ VeloDM

**Windows için Yüksek Performanslı, Açık Kaynaklı Çok Parçalı İndirme Yöneticisi**

*IDM, Free Download Manager (FDM) ve JDownloader'a modern, hafif ve reklamsız bir alternatif — Rust, Tokio, Tauri v2 ve React 19 ile geliştirildi.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.7-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?logo=windows&logoColor=white)](#hızlı-başlangıç--kaynaktan-derleme)

[English](README.md) | **Türkçe**

</div>

---

## Neden VeloDM?

Çoğu masaüstü indirme yöneticisi sizi bir ödün vermeye zorlar: **IDM** hızlıdır ancak kapalı kaynaklı ve ücretlidir; **JDownloader** güçlüdür ancak Java/RAM tüketimi yüksektir; **Electron tabanlı araçlar** ise yalnızca sistem tepsisinde beklerken bile yüzlerce megabayt bellek tüketir.

**VeloDM**, asenkron **Rust + Tokio** çok parçalı indirme motorunu şık bir **Tauri v2 + React** karanlık arayüzle birleştirir — minimum CPU ve bellek kullanımıyla yüksek hızlı paralel indirme, YouTube/HLS/DASH medya indirme ve tarayıcı entegrasyonu sunar.

| Özellik | VeloDM | IDM | FDM | JDownloader 2 |
| --- | :---: | :---: | :---: | :---: |
| Ücretsiz & Açık Kaynak (MIT) | ✅ | ❌ (Ücretli) | ❌ (Kapalı) | ⚠️ (Reklamlı) |
| Çok Parçalı Hızlandırma (16 bağlantıya kadar) | ✅ | ✅ | ✅ | ✅ |
| IDM Tarzı Parça Dağılımı & Anlık Hız Grafiği | ✅ | ✅ | ⚠️ | ❌ |
| Dahili YouTube / Playlist / HLS / DASH (`yt-dlp` + `ffmpeg`) | ✅ | ⚠️ (Temel) | ⚠️ (Eklenti) | ✅ |
| Native Messaging Tarayıcı Eklentileri (Chrome & Firefox/Zen) | ✅ | ✅ | ✅ | ⚠️ |
| Süresi Dolan Bağlantıyı Yenileme (Kaldığı Byte'tan Devam) | ✅ | ✅ | ❌ | ⚠️ |
| Hafif Yerel Çalışma Zamanı (Rust + WebView2, Electron/JVM Yok) | ✅ | ✅ | ✅ | ❌ |
| Dahili Çift Dil Desteği (İngilizce & Türkçe) | ✅ | ✅ | ✅ | ✅ |

---

## Öne Çıkan Özellikler

- **🚀 Çok Parçalı İndirme Motoru (1–16 Bağlantı)**: HTTP `Range` istekleriyle dosyaları paralel parçalara böler; desteklemeyen sunucularda otomatik tek bağlantıya geçer, duraklatma/devam ettirme durumunu SQLite'ta güvenle saklar.
- **📊 Canlı Parça Görselleştirici & Hız Grafiği**: Her parçanın ilerlemesini IDM tarzı segment çubuğuyla ve son 60 örneklik canlı SVG hız grafiğiyle takip edin.
- **🎬 Dahili Medya & Akış İndirici (`yt-dlp` + `ffmpeg`)**: YouTube tek videoları, seçilebilir oynatma listelerini (playlist), HLS (`.m3u8`) ve DASH (`.mpd`) akışlarını 4K/1080p/720p MP4 veya MP3/M4A olarak, isteğe bağlı `.srt` ya da gömülü altyazı ile tek tıkla indirin.
- **🌐 Chrome, Edge, Brave, Firefox & Zen Browser Eklentileri**: Tarayıcı indirmelerini yakalar, sayfadaki video akışlarını algılar, oturum bilgilerini (`Cookie`, `Referer`, `User-Agent`) aktarır ve Rust **Native Messaging Host** (`velodm-native-host.exe`) üzerinden VeloDM'i otomatik uyandırır.
- **🔄 Süresi Dolan Adresi Yenileme**: Zaman aşımına uğrayan indirme linklerini (güncel `Referer` / `Cookie` ile) değiştirin; dosya boyutu doğrulandıktan sonra kaldığı byte'tan kesintisiz devam edin.
- **⏱️ Kuyruk, Zamanlayıcı & Hız Sınırlayıcı**: Eşzamanlı görev sayısını belirleyin, otomatik başlangıç/durdurma saat aralığı tanımlayın, global veya görev bazlı hız limiti koyun ve tüm indirmeler bitince bilgisayarı Uyku Moduna alın veya Kapatın.
- **📋 Akıllı Otomasyon**: Uzantıya göre otomatik kategori klasörleme (`Videos`, `Music`, `Archives`, `Programs`, `Documents`), pano (clipboard) link izleyici, Windows ile sistem tepsisinde sessiz başlangıç (`--minimized`).
- **🌍 Çoklu Dil Desteği (`EN / TR`)**: Sistem dilini otomatik algılar; üst çubuktan veya Ayarlar penceresinden anında dil değiştirilebilir.

---

## Mimari

```mermaid
flowchart LR
    Browser["Tarayıcı Eklentisi\n(Chrome / Edge / Brave / Firefox / Zen)"]
    NativeHost["velodm-native-host.exe\n(Native Messaging stdio)"]
    Bridge["Yerel Köprü\n(127.0.0.1 Axum + X-VeloDM-Token)"]
    Engine["Rust İndirme Motoru\n(Tokio + Reqwest + Token Bucket)"]
    Media["Medya Sidecar'ları\n(yt-dlp + ffmpeg)"]
    DB["SQLite Depolama\n(%LOCALAPPDATA%\\VeloDM\\velodm.db)"]
    UI["Tauri v2 WebView Arayüzü\n(React 19 + TypeScript + Tailwind v4)"]

    Browser -->|stdio JSON| NativeHost
    NativeHost -->|Otomatik Uyandırma + HTTP| Bridge
    Browser -.->|HTTP Yedek Köprü| Bridge
    Bridge --> Engine
    UI <-->|Tauri IPC & Olaylar| Engine
    Engine --> Media
    Engine <--> DB
```

---

## Hızlı Başlangıç / Kaynaktan Derleme

### Gereksinimler
- **Windows 10 / 11** (WebView2 çalışma zamanı)
- **Node.js 20+** ve `npm`
- **Rust** kararlı sürüm (`rustup` + MSVC Build Tools)

### 1. Depoyu Klonlayın ve Bağımlılıkları Yükleyin
```powershell
git clone https://github.com/KynTrLabs/velodm.git
cd velodm
npm install
```

### 2. Medya Sidecar'larını İndirin (`yt-dlp` ve `ffmpeg`)
> Depoyu hafif tutmak için büyük ikili dosyalar Git'e dahil edilmemiştir. Resmi Windows derlemelerini `src-tauri/binaries/` klasörüne indirmek için şu betiği bir kez çalıştırın:

```powershell
.\scripts\setup-sidecars.ps1
```

### 3. Geliştirme Modunda Çalıştırın
```powershell
npm run tauri dev
```

### 4. Üretim Sürümünü Derleyin
```powershell
# Tauri masaüstü uygulamasını ve kurulum paketini derleyin
npm run tauri build

# Native Messaging Host ikilisini derleyin
cargo build --release --manifest-path src-tauri/Cargo.toml --bin velodm-native-host
```

---

## Tarayıcı Eklentisi Kurulumu

### Chromium (Google Chrome, Microsoft Edge, Brave)
1. `chrome://extensions` (veya `edge://extensions` / `brave://extensions`) sayfasını açın.
2. **Geliştirici modu**nu etkinleştirin.
3. **Paketlenmemiş öğe yükle** butonuna tıklayın ve `browser-extension/` klasörünü seçin.
4. Oluşan 32 karakterli Eklenti Kimliğini kopyalayıp Native Messaging Host kaydını yapın:
   ```powershell
   .\scripts\install-native-host.ps1 -ExtensionId "<EKLENTI_KIMLIGI>"
   ```

### Firefox ve Zen Browser
1. `about:debugging#/runtime/this-firefox` adresine gidin.
2. **Geçici Eklenti Yükle…** butonuna tıklayıp `browser-extension-firefox/manifest.json` dosyasını seçin.
3. Mozilla Native Messaging Host kaydını oluşturun (varsayılan Gecko ID `velodm@local.ext`):
   ```powershell
   .\scripts\install-native-host.ps1
   ```

> **İpucu:** Native Messaging olmadan HTTP yedek köprüsünü kullanmak isterseniz VeloDM → **Ayarlar & Köprü** ekranından `X-VeloDM-Token` değerini kopyalayıp eklenti açılır penceresine yapıştırabilirsiniz.

---

## Demo & Ekran Görüntüleri

<div align="center">
  <img src="./docs/media/velodm-preview.gif" alt="VeloDM Canlı Çok Segmentli İndirme Motoru Demosu" width="100%" />
</div>

<br />

| Ana Panel & 8 Parçalı Görselleştirici (TR) | Medya & 4K Akış İndirici (`yt-dlp`) |
| :---: | :---: |
| ![VeloDM Ana Panel TR](./docs/media/dashboard-tr.png) | ![VeloDM Medya İndirici](./docs/media/media-downloader-en.png) |

| İngilizce Arayüz (EN) |
| :---: |
| ![VeloDM Dashboard EN](./docs/media/dashboard-en.png) |

---

## Yol Haritası

- [ ] GitHub Actions CI/CD ile imzalı Windows kurulum paketleri (NSIS / MSI)
- [ ] Chrome Web Store ve Firefox Add-ons (AMO) resmi eklenti yayını
- [ ] macOS ve Linux çapraz platform desteği
- [ ] İndirme sonrası sağlama toplamı (`SHA-256` / `MD5`) doğrulaması
- [ ] Toplu URL içe aktarma (`.txt` / `.csv` / aralık desenleri)
- [ ] Proxy (HTTP / SOCKS5) ve özel kimlik doğrulama profilleri

---

## Katkıda Bulunma & Güvenlik

- Katkılarınızı bekliyoruz! Pull request açmadan önce [CONTRIBUTING.md](CONTRIBUTING.md) dosyasını inceleyin.
- Bir güvenlik açığı bildirmek için [SECURITY.md](SECURITY.md) yönergelerini izleyin.

---

## Lisans

VeloDM **MIT Lisansı** altında dağıtılmaktadır — ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.

Copyright © 2026 **KynTrLabs**
