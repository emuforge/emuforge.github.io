// Interactive Dark/Light per-image toggle and full-resolution lightbox for
// /frontend/ and /frontend/themes/. Zero dependencies, strict-CSP safe.
(function () {
  "use strict";

  function nextMode(mode) {
    return mode === "light" ? "dark" : "light";
  }

  function shotImageForMode(shot, mode) {
    if (!shot) return "";
    return mode === "light" ? (shot.light || shot.dark || "") : (shot.dark || shot.light || "");
  }

  function stepIndex(current, delta, total) {
    if (!total || total <= 0) return 0;
    return (current + delta + total) % total;
  }

  if (typeof module !== "undefined" && module.exports) {
    module.exports = { nextMode, shotImageForMode, stepIndex };
  }
  if (typeof document === "undefined") return;

  const figures = Array.from(document.querySelectorAll("[data-shot]"));
  if (!figures.length) return;

  function applyMode(fig, mode) {
    const clean = mode === "light" ? "light" : "dark";
    const src = shotImageForMode({ dark: fig.dataset.dark, light: fig.dataset.light }, clean);
    const img = fig.querySelector("img");
    if (img && src) img.src = src;
    fig.dataset.mode = clean;

    const btn = fig.querySelector("[data-shot-toggle]");
    if (btn) {
      const target = nextMode(clean);
      const label = btn.querySelector("[data-shot-label]");
      if (label) label.textContent = target === "light" ? "Light" : "Dark";
      const openBtn = fig.querySelector("[data-lightbox]");
      const title = openBtn ? (openBtn.dataset.title || "screenshot") : "screenshot";
      btn.setAttribute("aria-label", "Switch " + title + " to " + target + " theme");
      btn.dataset.targetMode = target;
    }
  }

  const globalButtons = Array.from(document.querySelectorAll("[data-global-mode]"));
  function syncGlobalButtons(mode) {
    for (const b of globalButtons) {
      b.setAttribute("aria-pressed", String(b.dataset.globalMode === mode));
    }
  }

  function setAllMode(mode) {
    const clean = mode === "light" ? "light" : "dark";
    for (const fig of figures) applyMode(fig, clean);
    syncGlobalButtons(clean);
  }

  // Respect visitor's OS light/dark preference on initial load.
  const prefersLight =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: light)").matches;
  setAllMode(prefersLight ? "light" : "dark");

  for (const b of globalButtons) {
    b.addEventListener("click", function () {
      setAllMode(b.dataset.globalMode);
    });
  }

  for (const fig of figures) {
    const toggle = fig.querySelector("[data-shot-toggle]");
    if (toggle) {
      toggle.addEventListener("click", function (ev) {
        ev.stopPropagation();
        applyMode(fig, nextMode(fig.dataset.mode));
      });
    }
  }

  // Accessible full-resolution lightbox (built cleanly via DOM APIs, no inline styles).
  const triggers = Array.from(document.querySelectorAll("[data-lightbox]"));
  if (!triggers.length) return;

  let activeIdx = -1;
  let activeMode = prefersLight ? "light" : "dark";
  let lastFocused = null;

  const overlay = document.createElement("div");
  overlay.className = "lb";
  overlay.setAttribute("role", "dialog");
  overlay.setAttribute("aria-modal", "true");
  overlay.setAttribute("aria-label", "Full-resolution screenshot inspector");
  overlay.hidden = true;

  const panel = document.createElement("div");
  panel.className = "lb-panel";

  const bar = document.createElement("div");
  bar.className = "lb-bar";

  const heading = document.createElement("div");
  heading.className = "lb-heading";
  const titleEl = document.createElement("b");
  titleEl.className = "lb-title";
  const counterEl = document.createElement("span");
  counterEl.className = "lb-count dim";
  heading.append(titleEl, counterEl);

  const controls = document.createElement("div");
  controls.className = "lb-controls";

  const modeBtn = document.createElement("button");
  modeBtn.type = "button";
  modeBtn.className = "lb-btn";
  modeBtn.textContent = "Light";

  const prevBtn = document.createElement("button");
  prevBtn.type = "button";
  prevBtn.className = "lb-btn";
  prevBtn.setAttribute("aria-label", "Previous screenshot");
  prevBtn.textContent = "Prev";

  const nextBtn = document.createElement("button");
  nextBtn.type = "button";
  nextBtn.className = "lb-btn";
  nextBtn.setAttribute("aria-label", "Next screenshot");
  nextBtn.textContent = "Next";

  const closeBtn = document.createElement("button");
  closeBtn.type = "button";
  closeBtn.className = "lb-btn lb-close";
  closeBtn.setAttribute("aria-label", "Close inspector");
  closeBtn.textContent = "Close";

  controls.append(modeBtn, prevBtn, nextBtn, closeBtn);
  bar.append(heading, controls);

  const stage = document.createElement("div");
  stage.className = "lb-stage";
  const stageImg = document.createElement("img");
  stageImg.className = "lb-img";
  stageImg.alt = "";
  stage.append(stageImg);

  const captionEl = document.createElement("p");
  captionEl.className = "lb-caption dim";

  panel.append(bar, stage, captionEl);
  overlay.append(panel);
  document.body.append(overlay);

  function renderLightbox() {
    if (activeIdx < 0 || activeIdx >= triggers.length) return;
    const trigger = triggers[activeIdx];
    const fig = trigger.closest("[data-shot]");
    const dark = fig ? fig.dataset.dark : "";
    const light = fig ? fig.dataset.light : "";
    const kind = trigger.dataset.kind || "desktop";
    const title = trigger.dataset.title || "";
    const caption = trigger.dataset.caption || "";

    stageImg.src = shotImageForMode({ dark, light }, activeMode);
    stageImg.alt = title + (caption ? ": " + caption : "");
    stage.classList.toggle("lb-mobile", kind === "mobile");
    stage.classList.toggle("lb-mobile-landscape", kind === "mobile-landscape");
    titleEl.textContent = title;
    captionEl.textContent = caption;
    counterEl.textContent =
      (activeIdx + 1) + " / " + triggers.length + " · " + (activeMode === "light" ? "Light" : "Dark");

    const flipTo = nextMode(activeMode);
    modeBtn.textContent = flipTo === "light" ? "Switch to Light" : "Switch to Dark";
    modeBtn.setAttribute("aria-label", "Switch preview to " + flipTo + " theme");
    prevBtn.hidden = triggers.length <= 1;
    nextBtn.hidden = triggers.length <= 1;
  }

  function openLightbox(idx) {
    lastFocused = document.activeElement;
    activeIdx = idx;
    const fig = triggers[idx].closest("[data-shot]");
    activeMode = fig && fig.dataset.mode === "light" ? "light" : "dark";
    renderLightbox();
    overlay.hidden = false;
    document.documentElement.classList.add("lb-open");
    closeBtn.focus();
  }

  function closeLightbox() {
    if (overlay.hidden) return;
    overlay.hidden = true;
    document.documentElement.classList.remove("lb-open");
    activeIdx = -1;
    if (lastFocused && typeof lastFocused.focus === "function") {
      lastFocused.focus();
    }
  }

  triggers.forEach(function (trigger, idx) {
    trigger.addEventListener("click", function () {
      openLightbox(idx);
    });
  });

  modeBtn.addEventListener("click", function () {
    activeMode = nextMode(activeMode);
    const fig = triggers[activeIdx] && triggers[activeIdx].closest("[data-shot]");
    if (fig) applyMode(fig, activeMode);
    renderLightbox();
  });

  prevBtn.addEventListener("click", function () {
    activeIdx = stepIndex(activeIdx, -1, triggers.length);
    const fig = triggers[activeIdx].closest("[data-shot]");
    activeMode = fig && fig.dataset.mode === "light" ? "light" : "dark";
    renderLightbox();
  });

  nextBtn.addEventListener("click", function () {
    activeIdx = stepIndex(activeIdx, 1, triggers.length);
    const fig = triggers[activeIdx].closest("[data-shot]");
    activeMode = fig && fig.dataset.mode === "light" ? "light" : "dark";
    renderLightbox();
  });

  closeBtn.addEventListener("click", closeLightbox);
  overlay.addEventListener("click", function (ev) {
    if (ev.target === overlay) closeLightbox();
  });

  document.addEventListener("keydown", function (ev) {
    if (overlay.hidden) return;
    if (ev.key === "Escape") {
      ev.preventDefault();
      closeLightbox();
    } else if (ev.key === "ArrowLeft" && triggers.length > 1) {
      ev.preventDefault();
      prevBtn.click();
    } else if (ev.key === "ArrowRight" && triggers.length > 1) {
      ev.preventDefault();
      nextBtn.click();
    } else if (ev.key === "t" || ev.key === "T") {
      ev.preventDefault();
      modeBtn.click();
    }
  });
})();
