(() => {
  const REPO = "teomurgi/origins-desk";
  const DEFAULT_TAG = "v0.4.0";
  const liveStatus = document.getElementById("live-status");

  function announce(msg) {
    if (liveStatus) {
      liveStatus.textContent = msg;
    }
  }

  // 1. Hero interactive preview tab switcher
  const previewTabs = Array.from(document.querySelectorAll("[data-preview-src]"));
  const previewImg = document.getElementById("hero-preview-img");
  const previewCaption = document.getElementById("hero-preview-caption");

  function selectPreviewTab(tab) {
    previewTabs.forEach((btn) => {
      btn.setAttribute("aria-selected", btn === tab ? "true" : "false");
    });
    if (previewImg) {
      previewImg.src = tab.dataset.previewSrc || "";
      previewImg.alt = tab.dataset.previewAlt || "";
    }
    if (previewCaption) {
      previewCaption.textContent = tab.dataset.previewCaption || "";
    }
  }

  previewTabs.forEach((tab, index) => {
    tab.addEventListener("click", () => selectPreviewTab(tab));
    tab.addEventListener("keydown", (event) => {
      if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
      event.preventDefault();
      const next =
        event.key === "ArrowRight"
          ? (index + 1) % previewTabs.length
          : (index - 1 + previewTabs.length) % previewTabs.length;
      previewTabs[next].focus();
      selectPreviewTab(previewTabs[next]);
    });
  });

  // 2. OS Install tab switcher + OS detection
  const osTabs = Array.from(document.querySelectorAll("[data-os-tab]"));
  const osPanels = {
    macos: document.getElementById("panel-macos"),
    windows: document.getElementById("panel-windows"),
    linux: document.getElementById("panel-linux"),
  };

  function selectOsTab(os) {
    const target = os === "windows" || os === "linux" ? os : "macos";
    osTabs.forEach((tab) => {
      const active = tab.dataset.osTab === target;
      tab.setAttribute("aria-selected", active ? "true" : "false");
    });
    Object.entries(osPanels).forEach(([key, panel]) => {
      if (panel) panel.hidden = key !== target;
    });
    updateHeroCta(target);
  }

  function detectPlatform() {
    const platform =
      (navigator.userAgentData && navigator.userAgentData.platform) ||
      navigator.platform ||
      navigator.userAgent ||
      "";
    if (/win/i.test(platform)) return "windows";
    if (/linux/i.test(platform) && !/android/i.test(platform)) return "linux";
    return "macos";
  }

  function updateHeroCta(os) {
    const heroBtn = document.getElementById("hero-download-btn");
    const heroLabel = document.getElementById("hero-download-label");
    if (!heroBtn || !heroLabel) return;
    if (os === "windows") {
      const winLink = document.getElementById("windows-download-link");
      heroLabel.textContent = "Download for Windows";
      if (winLink) heroBtn.href = winLink.href;
    } else if (os === "linux") {
      const linuxLink = document.getElementById("linux-download-link");
      heroLabel.textContent = "Install on Omarchy Linux";
      heroBtn.href = linuxLink && linuxLink.dataset.hasAsset === "true" ? linuxLink.href : "#download";
    } else {
      const macLink = document.getElementById("macos-download-link");
      heroLabel.textContent = "Download for macOS";
      if (macLink) heroBtn.href = macLink.href;
    }
  }

  osTabs.forEach((tab, index) => {
    tab.addEventListener("click", () => selectOsTab(tab.dataset.osTab));
    tab.addEventListener("keydown", (event) => {
      if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
      event.preventDefault();
      const next =
        event.key === "ArrowRight"
          ? (index + 1) % osTabs.length
          : (index - 1 + osTabs.length) % osTabs.length;
      osTabs[next].focus();
      selectOsTab(osTabs[next].dataset.osTab);
    });
  });

  const detectedOs = detectPlatform();
  selectOsTab(detectedOs);

  // 3. Copy-to-clipboard buttons
  document.querySelectorAll("[data-copy-target]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const target = document.getElementById(btn.dataset.copyTarget);
      if (!target) return;
      const text = target.textContent || "";
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = "Copied";
        btn.classList.add("is-copied");
        announce("Command copied to clipboard");
        window.setTimeout(() => {
          btn.textContent = "Copy";
          btn.classList.remove("is-copied");
        }, 1600);
      } catch {
        announce("Copy failed; select the code block manually.");
      }
    });
  });

  // 4. Screenshot Lightbox
  const lightbox = document.getElementById("lightbox");
  const lightboxMedia = document.getElementById("lightbox-media");
  const lightboxCaption = document.getElementById("lightbox-caption");
  const lightboxClose = document.getElementById("lightbox-close");
  let lastTrigger = null;

  function openLightbox(src, alt, caption, trigger) {
    if (!lightbox || !lightboxMedia || !lightboxCaption) return;
    lastTrigger = trigger || document.activeElement;
    const img = document.createElement("img");
    img.className = "s-lightbox__img";
    img.src = src;
    img.alt = alt || caption || "Origins Desk screenshot";
    lightboxMedia.replaceChildren(img);
    lightboxCaption.textContent = caption || alt || "";
    lightbox.hidden = false;
    if (lightboxClose) lightboxClose.focus();
  }

  function closeLightbox() {
    if (!lightbox) return;
    lightbox.hidden = true;
    if (lightboxMedia) lightboxMedia.replaceChildren();
    if (lastTrigger && typeof lastTrigger.focus === "function") {
      lastTrigger.focus();
    }
  }

  document.querySelectorAll("[data-zoom-src]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const img = btn.querySelector("img");
      openLightbox(
        btn.dataset.zoomSrc,
        img ? img.alt : "",
        btn.dataset.zoomCaption || "",
        btn
      );
    });
  });

  const heroZoom = document.getElementById("hero-preview-zoom");
  const heroExpand = document.getElementById("hero-preview-expand");
  [heroZoom, heroExpand].forEach((trigger) => {
    if (!trigger) return;
    trigger.addEventListener("click", () => {
      if (!previewImg) return;
      openLightbox(
        previewImg.src,
        previewImg.alt,
        previewCaption ? previewCaption.textContent : "",
        trigger
      );
    });
  });

  if (lightboxClose) lightboxClose.addEventListener("click", closeLightbox);
  if (lightbox) {
    lightbox.addEventListener("click", (event) => {
      if (event.target === lightbox) closeLightbox();
    });
  }
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && lightbox && !lightbox.hidden) {
      closeLightbox();
    }
  });

  // 5. Progressive GitHub Releases API hydration (keeps v0.4.0 static fallback on failure)
  function formatMb(bytes) {
    if (!bytes || Number.isNaN(bytes)) return "";
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
    headers: { Accept: "application/vnd.github+json" },
  })
    .then((res) => (res.ok ? res.json() : null))
    .then((release) => {
      if (!release || !release.tag_name) return;
      const tag = release.tag_name;
      const ver = tag.replace(/^v/, "");
      document.querySelectorAll("[data-release-version]").forEach((el) => {
        el.textContent = tag;
      });
      const releasePageLink = document.getElementById("release-page-link");
      if (releasePageLink && release.html_url) {
        releasePageLink.href = release.html_url;
      }

      const assets = Array.isArray(release.assets) ? release.assets : [];
      const macAsset = assets.find((a) => /macos-universal\.zip$/i.test(a.name));
      const winAsset = assets.find((a) => /windows-x64\.zip$/i.test(a.name));
      const linuxAsset = assets.find((a) => /x86_64\.pkg\.tar\.zst$/i.test(a.name));
      const sumAsset = assets.find((a) => /^SHA256SUMS\.txt$/i.test(a.name));

      if (sumAsset && sumAsset.browser_download_url) {
        const sumLink = document.getElementById("release-checksums-link");
        if (sumLink) sumLink.href = sumAsset.browser_download_url;
      }

      if (macAsset) {
        const link = document.getElementById("macos-download-link");
        const meta = document.getElementById("macos-asset-meta");
        const zipName = document.getElementById("macos-zip-name");
        const sizeEl = document.querySelector("[data-macos-size]");
        if (link) link.href = macAsset.browser_download_url;
        if (zipName) zipName.textContent = macAsset.name;
        if (meta) {
          meta.textContent = `${macAsset.name} · Apple Silicon & Intel · Ad-hoc signed`;
        }
        if (sizeEl && macAsset.size) sizeEl.textContent = formatMb(macAsset.size);
      }

      if (winAsset) {
        const link = document.getElementById("windows-download-link");
        const meta = document.getElementById("windows-asset-meta");
        const zipName = document.getElementById("windows-zip-name");
        const sizeEl = document.querySelector("[data-windows-size]");
        if (link) link.href = winAsset.browser_download_url;
        if (zipName) zipName.textContent = winAsset.name;
        if (meta) {
          meta.textContent = `${winAsset.name} · Bundled SQLite, fonts & UI assets`;
        }
        if (sizeEl && winAsset.size) sizeEl.textContent = formatMb(winAsset.size);
      }

      if (linuxAsset) {
        const link = document.getElementById("linux-download-link");
        const meta = document.getElementById("linux-asset-meta");
        const sizeEl = document.querySelector("[data-linux-size]");
        if (link) {
          link.href = linuxAsset.browser_download_url;
          link.dataset.hasAsset = "true";
        }
        if (meta) {
          meta.textContent = `${linuxAsset.name} · Native Arch package · Reads Steam Proton cache`;
        }
        if (sizeEl && linuxAsset.size) sizeEl.textContent = formatMb(linuxAsset.size);
      }

      if (tag !== DEFAULT_TAG) {
        const barText = document.getElementById("release-meta-text");
        if (barText) {
          barText.textContent = `Latest release ${ver} · Universal macOS, Windows x64 & Omarchy Linux builds`;
        }
      }
      updateHeroCta(detectedOs);
    })
    .catch(() => {
      // Static v0.4.0 fallback remains active.
    });
})();
