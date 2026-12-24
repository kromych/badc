// The example menu: a WAI-ARIA tree in a popup, with the examples that run
// everywhere at the root and the others in collapsible groups (Linux, macOS,
// Windows, Windows -> Drivers). A button beside an example's row, outside the
// tree's rows, and Ctrl+C or Cmd+C on the row copy the example's link.

function slugId(path) {
  return "example-grp-" + path.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
}

function rowText(row) {
  return (row.querySelector(".example-row-label")?.textContent || "").trim().toLowerCase();
}

export function createExamplePicker({
  rootEl,
  triggerEl,
  triggerTextEl,
  menuEl,
  tree,
  getLanguagesLabel,
  onSelect,
  onCopyLink,
}) {
  let currentValue = "";
  let openState = false;
  let typeAheadBuf = "";
  let typeAheadTimer = 0;

  // exampleId -> { name, title, rowEl, ancestorPaths }
  const itemsById = new Map();
  // groupPath -> { headerEl, childrenEl }
  const groupsByPath = new Map();

  function clearTypeAhead() {
    clearTimeout(typeAheadTimer);
    typeAheadBuf = "";
  }

  function renderLeaf(ex, level, ancestorPaths) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "example-row example-item-row";
    btn.setAttribute("role", "treeitem");
    btn.setAttribute("aria-level", String(level));
    btn.setAttribute("aria-selected", "false");
    btn.tabIndex = -1;
    btn.dataset.exampleId = ex.id;
    const parentPath = ancestorPaths[ancestorPaths.length - 1];
    if (parentPath) btn.dataset.parentGroup = parentPath;

    const langs = getLanguagesLabel ? getLanguagesLabel(ex) : "";
    const breadcrumb = parentPath ? `${parentPath.replaceAll("/", " / ")} / ${ex.name}` : ex.name;
    btn.title = langs ? `${breadcrumb} -- ${langs}` : breadcrumb;

    const check = document.createElement("span");
    check.className = "example-check";
    check.setAttribute("aria-hidden", "true");
    check.textContent = "\u2713";

    const label = document.createElement("span");
    label.className = "example-row-label";
    label.textContent = ex.name;

    btn.append(check, label);
    itemsById.set(ex.id, { name: ex.name, title: btn.title, rowEl: btn, ancestorPaths });
    if (!onCopyLink) return btn;
    btn.setAttribute("aria-keyshortcuts", "Control+C Meta+C");
    const leaf = document.createElement("div");
    leaf.className = "example-leaf";
    leaf.setAttribute("role", "none");
    const copy = document.createElement("button");
    copy.type = "button";
    copy.className = "example-copy-link";
    copy.tabIndex = -1;
    copy.dataset.exampleId = ex.id;
    copy.title = `Copy link to ${ex.name}`;
    copy.setAttribute("aria-label", copy.title);
    copy.innerHTML = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6.5 9.5l3-3M7 4.5l1-1a2.5 2.5 0 013.5 3.5l-1 1M9 11.5l-1 1A2.5 2.5 0 014.5 9l1-1"/></svg>';
    leaf.append(btn, copy);
    return leaf;
  }

  function renderGroup(groupNode, level, ancestorPaths) {
    const wrap = document.createElement("div");
    wrap.className = "example-group";
    wrap.setAttribute("role", "none");
    wrap.dataset.groupPath = groupNode.path;

    const childrenId = slugId(groupNode.path);
    const parentPath = ancestorPaths[ancestorPaths.length - 1];

    const header = document.createElement("button");
    header.type = "button";
    header.className = "example-row example-group-row";
    header.setAttribute("role", "treeitem");
    header.setAttribute("aria-level", String(level));
    header.setAttribute("aria-expanded", "false");
    header.setAttribute("aria-owns", childrenId);
    header.tabIndex = -1;
    header.dataset.groupPath = groupNode.path;
    if (parentPath) header.dataset.parentGroup = parentPath;

    const chevron = document.createElement("span");
    chevron.className = "example-chevron";
    chevron.setAttribute("aria-hidden", "true");
    chevron.textContent = "\u25B8";

    const label = document.createElement("span");
    label.className = "example-row-label";
    label.textContent = groupNode.label;

    const count = document.createElement("span");
    count.className = "example-group-count";
    count.textContent = String(groupNode.count);
    count.setAttribute("aria-hidden", "true");

    header.append(chevron, label, count);

    const children = document.createElement("div");
    children.id = childrenId;
    children.className = "example-group-children hidden";
    children.setAttribute("role", "group");
    children.setAttribute("aria-label", groupNode.label);

    const nextAncestors = [...ancestorPaths, groupNode.path];
    for (const ex of groupNode.items) {
      children.appendChild(renderLeaf(ex, level + 1, nextAncestors));
    }
    for (const sub of groupNode.groups) {
      children.appendChild(renderGroup(sub, level + 1, nextAncestors));
    }

    groupsByPath.set(groupNode.path, { headerEl: header, childrenEl: children });
    wrap.append(header, children);
    return wrap;
  }

  function buildDom() {
    menuEl.textContent = "";
    itemsById.clear();
    groupsByPath.clear();

    for (const ex of tree.items) {
      menuEl.appendChild(renderLeaf(ex, 1, []));
    }
    if (tree.items.length > 0 && tree.groups.length > 0) {
      const divider = document.createElement("div");
      divider.className = "example-divider";
      divider.setAttribute("role", "separator");
      menuEl.appendChild(divider);
    }
    for (const groupNode of tree.groups) {
      menuEl.appendChild(renderGroup(groupNode, 1, []));
    }
  }

  function setGroupExpanded(path, expanded) {
    const entry = groupsByPath.get(path);
    if (!entry) return;
    entry.headerEl.setAttribute("aria-expanded", expanded ? "true" : "false");
    entry.childrenEl.classList.toggle("hidden", !expanded);
  }

  function revealGroup(path) {
    const entry = groupsByPath.get(path);
    if (!entry || !openState) return;
    const menuRect = menuEl.getBoundingClientRect();
    const headerRect = entry.headerEl.getBoundingClientRect();
    const childrenRect = entry.childrenEl.getBoundingClientRect();
    if (childrenRect.bottom > menuRect.bottom) {
      const need = childrenRect.bottom - menuRect.bottom + 8;
      const maxScroll = Math.max(0, headerRect.top - menuRect.top - 8);
      menuEl.scrollTop += Math.min(need, maxScroll);
    }
  }

  function toggleGroup(path, nextExpanded) {
    const entry = groupsByPath.get(path);
    if (!entry) return;
    const expand = nextExpanded ?? entry.headerEl.getAttribute("aria-expanded") !== "true";
    setGroupExpanded(path, expand);
    positionMenu();
    focusRow(entry.headerEl);
    if (expand) revealGroup(path);
  }

  function visibleRows() {
    const rows = [];
    const walk = (container) => {
      for (const child of container.children) {
        if (child.classList.contains("example-item-row")) {
          rows.push(child);
        } else if (child.classList.contains("example-leaf")) {
          rows.push(child.firstElementChild);
        } else if (child.classList.contains("example-group")) {
          const header = child.firstElementChild;
          const body = header?.nextElementSibling;
          if (header) rows.push(header);
          if (body && !body.classList.contains("hidden")) walk(body);
        }
      }
    };
    walk(menuEl);
    return rows;
  }

  function focusRow(row) {
    if (!row) return;
    for (const el of menuEl.querySelectorAll('.example-row[tabindex="0"]')) {
      el.tabIndex = -1;
    }
    row.tabIndex = 0;
    row.focus();
    row.scrollIntoView({ block: "nearest" });
  }

  function positionMenu() {
    const margin = 10;
    const rootRect = rootEl.getBoundingClientRect();
    const availBelow = Math.floor(window.innerHeight - rootRect.bottom - 14);
    menuEl.style.maxHeight = availBelow > 0 ? `${Math.max(120, Math.min(720, availBelow))}px` : "";
    menuEl.style.left = "";
    const menuRect = menuEl.getBoundingClientRect();
    if (menuRect.right > window.innerWidth - margin) {
      const overflow = menuRect.right - (window.innerWidth - margin);
      const minLeft = -(rootRect.left - margin);
      menuEl.style.left = `${Math.round(Math.max(minLeft, -overflow))}px`;
    }
  }

  function open({ focusTarget = "selected" } = {}) {
    if (!openState) {
      const selected = itemsById.get(currentValue);
      if (selected) {
        for (const p of selected.ancestorPaths) setGroupExpanded(p, true);
      }
      openState = true;
      menuEl.classList.remove("hidden");
      rootEl.classList.add("is-open");
      triggerEl.setAttribute("aria-expanded", "true");
      positionMenu();
    }
    const rows = visibleRows();
    const target =
      focusTarget === "selected" && currentValue
        ? itemsById.get(currentValue)?.rowEl
        : focusTarget === "last"
          ? rows[rows.length - 1]
          : null;
    focusRow(target || rows[0]);
  }

  function close({ returnFocus = false } = {}) {
    if (!openState) return;
    clearTypeAhead();
    openState = false;
    menuEl.classList.add("hidden");
    rootEl.classList.remove("is-open");
    triggerEl.setAttribute("aria-expanded", "false");
    if (returnFocus) triggerEl.focus();
  }

  function toggle() {
    if (openState) close({ returnFocus: true });
    else open({ focusTarget: "selected" });
  }

  function setValue(id) {
    const next = id && itemsById.has(id) ? id : "";
    currentValue = next;
    for (const [itemId, entry] of itemsById) {
      const selected = itemId === next;
      entry.rowEl.setAttribute("aria-selected", selected ? "true" : "false");
      entry.rowEl.classList.toggle("is-selected", selected);
    }
    const entry = itemsById.get(next);
    triggerTextEl.textContent = entry ? entry.name : "Choose\u2026";
    triggerTextEl.classList.toggle("is-placeholder", !entry);
    triggerEl.title = entry ? entry.title : "Load a sample program";
  }

  function activateRow(row) {
    if (!row) return;
    if (row.classList.contains("example-group-row")) {
      toggleGroup(row.dataset.groupPath);
    } else if (row.classList.contains("example-item-row")) {
      close({ returnFocus: true });
      if (onSelect) onSelect(row.dataset.exampleId);
    }
  }

  // A click anywhere on the button toggles the menu.
  rootEl.addEventListener("click", (e) => {
    if (menuEl.contains(e.target)) return;
    e.stopPropagation();
    toggle();
  });

  triggerEl.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      open({ focusTarget: "selected" });
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      open({ focusTarget: "last" });
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      toggle();
    }
  });

  menuEl.addEventListener("click", (e) => {
    const copy = e.target.closest(".example-copy-link");
    if (copy) {
      onCopyLink(copy.dataset.exampleId);
      return;
    }
    const row = e.target.closest(".example-row");
    if (!row || !menuEl.contains(row)) return;
    clearTypeAhead();
    activateRow(row);
  });

  // The keys of a WAI-ARIA tree.
  menuEl.addEventListener("keydown", (e) => {
    const current = document.activeElement?.closest(".example-row");
    const rows = visibleRows();
    const idx = current ? rows.indexOf(current) : -1;
    if (onCopyLink && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c" &&
        current?.classList.contains("example-item-row")) {
      e.preventDefault();
      onCopyLink(current.dataset.exampleId);
      return;
    }

    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        clearTypeAhead();
        focusRow(rows[idx >= 0 ? Math.min(rows.length - 1, idx + 1) : 0]);
        return;

      case "ArrowUp":
        e.preventDefault();
        clearTypeAhead();
        focusRow(rows[idx >= 0 ? Math.max(0, idx - 1) : rows.length - 1]);
        return;

      case "Home":
        e.preventDefault();
        clearTypeAhead();
        focusRow(rows[0]);
        return;

      case "End":
        e.preventDefault();
        clearTypeAhead();
        focusRow(rows[rows.length - 1]);
        return;

      case "ArrowRight": {
        e.preventDefault();
        clearTypeAhead();
        if (!current?.classList.contains("example-group-row")) return;
        const path = current.dataset.groupPath;
        if (current.getAttribute("aria-expanded") !== "true") {
          toggleGroup(path, true);
        } else {
          focusRow(groupsByPath.get(path)?.childrenEl.querySelector(".example-row"));
        }
        return;
      }

      case "ArrowLeft": {
        e.preventDefault();
        clearTypeAhead();
        if (!current) return;
        if (
          current.classList.contains("example-group-row") &&
          current.getAttribute("aria-expanded") === "true"
        ) {
          toggleGroup(current.dataset.groupPath, false);
          return;
        }
        const parentPath = current.dataset.parentGroup;
        if (parentPath) focusRow(groupsByPath.get(parentPath)?.headerEl);
        return;
      }

      case "Enter":
      case " ":
        e.preventDefault();
        clearTypeAhead();
        activateRow(current);
        return;

      case "Tab":
        close({ returnFocus: false });
        return;

      default: {
        if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
          const ch = e.key.toLowerCase();
          clearTimeout(typeAheadTimer);
          typeAheadBuf += ch;
          typeAheadTimer = setTimeout(() => {
            typeAheadBuf = "";
          }, 600);

          const start = idx >= 0 ? idx : 0;
          const fromCurrent = [...rows.slice(start), ...rows.slice(0, start)];
          const afterCurrent =
            idx >= 0 ? [...rows.slice(idx + 1), ...rows.slice(0, idx + 1)] : rows;
          const repeatedChar =
            typeAheadBuf.length > 1 && [...typeAheadBuf].every((c) => c === ch);

          const match =
            repeatedChar || typeAheadBuf.length === 1
              ? afterCurrent.find((r) => rowText(r).startsWith(ch))
              : fromCurrent.find((r) => rowText(r).startsWith(typeAheadBuf)) ||
                afterCurrent.find((r) => rowText(r).startsWith(ch));
          if (match) {
            e.preventDefault();
            focusRow(match);
          }
        }
      }
    }
  });

  // A press outside the menu, or Escape, closes it.
  document.addEventListener("pointerdown", (e) => {
    if (openState && !rootEl.contains(e.target)) {
      close({ returnFocus: false });
    }
  });

  document.addEventListener("keydown", (e) => {
    if (openState && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close({ returnFocus: true });
    }
  });

  window.addEventListener("resize", () => {
    if (openState) positionMenu();
  });

  buildDom();
  setValue("");

  return {
    getValue: () => currentValue,
    setValue,
    close,
    isOpen: () => openState,
  };
}
