// The header's color-scheme menu: a WAI-ARIA menu button whose items are
// System, Light, Dark, the active named scheme, and "More schemes...".

export function createThemeMenu({ rootEl, buttonEl, menuEl, namedEl, namedLabelEl, moreEl, onChoose, onMore }) {
  let openState = false;

  const items = () => [...menuEl.querySelectorAll(".theme-item")].filter((el) => !el.classList.contains("hidden"));

  function focusItem(item) {
    if (item) item.focus();
  }

  // A right-aligned menu that would cross the viewport's left edge moves right.
  function positionMenu() {
    const margin = 10;
    menuEl.style.right = "";
    const rect = menuEl.getBoundingClientRect();
    if (rect.left < margin) menuEl.style.right = `${Math.round(rect.left - margin)}px`;
  }

  function open(focus = "first") {
    if (!openState) {
      openState = true;
      menuEl.classList.remove("hidden");
      rootEl.classList.add("is-open");
      buttonEl.setAttribute("aria-expanded", "true");
      positionMenu();
    }
    const list = items();
    focusItem(focus === "last" ? list[list.length - 1] : list[0]);
  }

  function close({ returnFocus = false } = {}) {
    if (!openState) return;
    openState = false;
    menuEl.classList.add("hidden");
    rootEl.classList.remove("is-open");
    buttonEl.setAttribute("aria-expanded", "false");
    if (returnFocus) buttonEl.focus();
  }

  function activate(item) {
    if (!item) return;
    if (item === moreEl) {
      close();
      onMore();
      return;
    }
    close({ returnFocus: true });
    if (item.dataset.themeChoice) onChoose(item.dataset.themeChoice);
  }

  buttonEl.addEventListener("click", () => {
    if (openState) close({ returnFocus: true });
    else open();
  });

  buttonEl.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      open("first");
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      open("last");
    }
  });

  menuEl.addEventListener("click", (e) => activate(e.target.closest(".theme-item")));

  menuEl.addEventListener("keydown", (e) => {
    const list = items();
    const idx = list.indexOf(document.activeElement);
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        focusItem(list[(idx + 1) % list.length]);
        return;
      case "ArrowUp":
        e.preventDefault();
        focusItem(list[(idx - 1 + list.length) % list.length]);
        return;
      case "Home":
        e.preventDefault();
        focusItem(list[0]);
        return;
      case "End":
        e.preventDefault();
        focusItem(list[list.length - 1]);
        return;
      case "Enter":
      case " ":
        e.preventDefault();
        activate(list[idx]);
        return;
      case "Escape":
        e.preventDefault();
        e.stopPropagation();
        close({ returnFocus: true });
        return;
      case "Tab":
        // The tab sequence continues from the button.
        close({ returnFocus: true });
        return;
    }
  });

  document.addEventListener("pointerdown", (e) => {
    if (openState && !rootEl.contains(e.target)) close();
  });

  window.addEventListener("resize", () => {
    if (openState) positionMenu();
  });

  // `theme` is the setting's value, `label` its name, and `icon` one of
  // "system", "sun" and "moon".
  function sync({ theme, label, icon }) {
    let named = true;
    for (const item of menuEl.querySelectorAll("[data-theme-choice]")) {
      const checked = item.dataset.themeChoice === theme;
      if (checked) named = false;
      item.setAttribute("aria-checked", checked ? "true" : "false");
    }
    namedEl.classList.toggle("hidden", !named);
    namedEl.setAttribute("aria-checked", named ? "true" : "false");
    namedLabelEl.textContent = named ? label : "";
    buttonEl.dataset.icon = icon;
    buttonEl.setAttribute("aria-label", `Color scheme: ${label}`);
    buttonEl.title = `Color scheme: ${label}`;
  }

  return { sync, close, isOpen: () => openState };
}
