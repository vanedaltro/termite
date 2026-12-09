// Termite website: tabs, copy buttons, the screenshot lightbox and search. No dependencies.
document.documentElement.classList.add("js");

document.addEventListener("DOMContentLoaded", () => {
  // Tabs follow the WAI-ARIA pattern: arrows, Home and End move between tabs.
  // A chosen language is remembered and applied to every tab group on the site.
  const select = (tabs, tab, focus) => {
    tabs.querySelectorAll('[role="tab"]').forEach((other) => {
      const on = other === tab;
      other.setAttribute("aria-selected", String(on));
      other.tabIndex = on ? 0 : -1;
      document.getElementById(other.getAttribute("aria-controls")).hidden = !on;
    });
    if (focus) tab.focus();
  };
  const remembered = (() => { try { return localStorage.getItem("termite-lang"); } catch { return null; } })();
  document.querySelectorAll(".tabs").forEach((tabs) => {
    const list = [...tabs.querySelectorAll('[role="tab"]')];
    const start = list.find((tab) => tab.id.endsWith(`-tab-${remembered}`)) || list[0];
    select(tabs, start, false);
    list.forEach((tab, index) => {
      tab.addEventListener("click", () => {
        select(tabs, tab, false);
        try { localStorage.setItem("termite-lang", tab.id.split("-tab-")[1]); } catch { /* private mode */ }
      });
      tab.addEventListener("keydown", (event) => {
        const moves = { ArrowRight: index + 1, ArrowLeft: index - 1, Home: 0, End: list.length - 1 };
        if (!(event.key in moves)) return;
        event.preventDefault();
        select(tabs, list[(moves[event.key] + list.length) % list.length], true);
      });
    });
  });

  // Copy buttons copy the code block they sit in.
  document.querySelectorAll(".copy").forEach((button) => {
    button.addEventListener("click", async () => {
      const code = button.parentElement.querySelector("code");
      try {
        await navigator.clipboard.writeText(code.innerText.replace(/\n$/, ""));
        button.textContent = "Copied";
      } catch {
        button.textContent = "Press Ctrl+C";
        const range = document.createRange();
        range.selectNodeContents(code);
        getSelection().removeAllRanges();
        getSelection().addRange(range);
      }
      button.classList.add("done");
      setTimeout(() => { button.textContent = "Copy"; button.classList.remove("done"); }, 1600);
    });
  });

  // Screenshots open full size in a dialog; Escape or a click closes it.
  const box = document.querySelector("dialog.lightbox");
  if (box && typeof box.showModal === "function") {
    const image = box.querySelector("img");
    const caption = box.querySelector(".lightbox-caption");
    document.querySelectorAll("a.zoom").forEach((link) => {
      link.addEventListener("click", (event) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey) return;
        event.preventDefault();
        const thumb = link.querySelector("img");
        image.src = link.href;
        image.alt = thumb.alt;
        const title = link.closest("figure")?.querySelector("h3");
        caption.textContent = title ? title.textContent : "";
        box.showModal();
      });
    });
    box.addEventListener("click", () => box.close());
    box.addEventListener("close", () => { image.removeAttribute("src"); });
  }
});

// Search. site/build.py writes search-index.js (pages, guide sections and API
// symbols); it loads the first time someone searches. The header box is a
// WAI-ARIA combobox: arrows choose a result, Enter opens it (or the search
// page when none is chosen), Escape closes the list, and "/" focuses the box.
const TermiteSearch = (() => {
  const KINDS = { python: "Python", go: "Go", c: "C", cpp: "C++", rust: "Rust", page: "Page", section: "Guide" };
  const FILTERS = { python: ["python"], py: ["python"], go: ["go"], c: ["c"], cpp: ["cpp"], "c++": ["cpp"],
    rust: ["rust"], guide: ["page", "section"], guides: ["page", "section"], page: ["page", "section"] };
  let loading = null;
  const prepare = (data) => data.entries.map(([title, url, kind, context, text]) => {
    const name = title.toLowerCase().replace(/::/g, ".");
    return { title, url, kind, context, text, name, last: name.split(/[.\/]/).pop(),
      rest: `${context} ${text}`.toLowerCase().replace(/::/g, ".") };
  });
  const load = (root) => {
    if (!loading) {
      loading = new Promise((resolve, reject) => {
        if (window.TERMITE_SEARCH_INDEX) { resolve(prepare(window.TERMITE_SEARCH_INDEX)); return; }
        const script = document.createElement("script");
        script.src = `${root}search-index.js`;
        script.onload = () => resolve(prepare(window.TERMITE_SEARCH_INDEX));
        script.onerror = () => { loading = null; reject(new Error("the search index did not load")); };
        document.head.append(script);
      });
    }
    return loading;
  };
  const parse = (query) => {
    let text = query.trim().toLowerCase().replace(/::/g, ".");
    let kinds = null;
    const filter = text.match(/^([a-z+]+):\s*(.*)$/);
    if (filter && FILTERS[filter[1]]) { kinds = FILTERS[filter[1]]; text = filter[2]; }
    return { kinds, terms: text.split(/\s+/).filter(Boolean) };
  };
  const score = (entry, terms) => {
    let total = 0;
    for (const term of terms) {
      let points = 0;
      if (entry.name === term) points = 100;
      else if (entry.last === term) points = 90;
      else if (entry.name.startsWith(term)) points = 70;
      else if (entry.last.startsWith(term)) points = 60;
      else if (entry.name.includes(term)) points = 40;
      else if (entry.rest.includes(term)) points = 10;
      else return 0;
      total += points;
    }
    return total + (entry.kind === "page" ? 6 : 0);
  };
  // On an API page, that language's symbols rank first among equal matches.
  const pageLanguage = (location.pathname.match(/\/api\/(python|go|c|cpp)\//) || [])[1]
    || (/\/api\/termite(_render)?\//.test(location.pathname) ? "rust" : null);
  const run = (entries, query, limit) => {
    const { kinds, terms } = parse(query);
    if (!terms.length) return { total: 0, results: [] };
    const exact = query.trim().toLowerCase();
    const found = [];
    for (const entry of entries) {
      if (kinds && !kinds.includes(entry.kind)) continue;
      let points = score(entry, terms);
      if (!points) continue;
      if (entry.title.toLowerCase() === exact) points += 20; // written exactly, such as Session::poll
      if (entry.kind === pageLanguage) points += 15;
      found.push([points, entry]);
    }
    found.sort((a, b) => b[0] - a[0] || a[1].title.length - b[1].title.length || a[1].title.localeCompare(b[1].title));
    return { total: found.length, results: found.slice(0, limit).map(([, entry]) => entry) };
  };
  const label = (entry) => entry.context || KINDS[entry.kind] || "";
  return { load, run, label, KINDS };
})();

document.addEventListener("DOMContentLoaded", () => {
  const form = document.querySelector("form.site-search");
  if (!form) return;
  const root = form.dataset.root || "";
  const input = form.querySelector('[role="combobox"]');
  const list = form.querySelector('[role="listbox"]');
  const status = form.querySelector('[role="status"]');
  let options = [];
  let active = -1;
  let query = "";

  const close = () => {
    list.hidden = true;
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-activedescendant");
    active = -1;
  };
  const choose = (index) => {
    options.forEach((option, n) => option.setAttribute("aria-selected", String(n === index)));
    active = index;
    if (index < 0) { input.removeAttribute("aria-activedescendant"); return; }
    input.setAttribute("aria-activedescendant", options[index].id);
    options[index].scrollIntoView({ block: "nearest" });
  };
  const open = (option) => { window.location.href = option.dataset.href; };
  const option = (id, href, title, detail) => {
    const item = document.createElement("li");
    item.id = id;
    item.setAttribute("role", "option");
    item.setAttribute("aria-selected", "false");
    item.dataset.href = href;
    const name = document.createElement("span");
    name.className = "result-title";
    name.textContent = title;
    const kind = document.createElement("span");
    kind.className = "result-kind";
    kind.textContent = detail;
    item.append(name, kind);
    item.addEventListener("mousedown", (event) => event.preventDefault());
    item.addEventListener("click", () => open(item));
    return item;
  };
  const update = async () => {
    query = input.value;
    if (!query.trim()) { list.replaceChildren(); options = []; close(); status.textContent = ""; return; }
    let entries;
    try { entries = await TermiteSearch.load(root); } catch {
      status.textContent = "Search is unavailable: the index did not load.";
      return;
    }
    if (input.value !== query) return; // a newer query is on its way
    const { total, results } = TermiteSearch.run(entries, query, 10);
    options = results.map((entry, n) => option(`site-search-option-${n}`, root + entry.url, entry.title,
      TermiteSearch.label(entry)));
    if (total > results.length) {
      options.push(option("site-search-option-all", `${root}search.html?q=${encodeURIComponent(query)}`,
        `Show all ${total} results`, "Search page"));
    }
    if (!options.length) {
      const empty = document.createElement("li");
      empty.className = "result-empty";
      empty.setAttribute("role", "option");
      empty.setAttribute("aria-disabled", "true");
      empty.textContent = "No results";
      list.replaceChildren(empty);
    } else {
      list.replaceChildren(...options);
    }
    list.hidden = false;
    input.setAttribute("aria-expanded", "true");
    choose(-1);
    status.textContent = total ? `${total} result${total === 1 ? "" : "s"}. Use the arrow keys to choose one.` : "No results.";
  };

  input.addEventListener("input", update);
  input.addEventListener("focus", () => { TermiteSearch.load(root).catch(() => {}); if (input.value.trim()) update(); });
  input.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (list.hidden) { update(); return; }
      if (!options.length) return;
      const step = event.key === "ArrowDown" ? 1 : -1;
      choose(active < 0 ? (step > 0 ? 0 : options.length - 1) : (active + step + options.length) % options.length);
    } else if (event.key === "Enter" && active >= 0 && !list.hidden) {
      event.preventDefault();
      open(options[active]);
    } else if (event.key === "Escape") {
      if (!list.hidden) { event.preventDefault(); close(); } else if (input.value) { input.value = ""; update(); }
    } else if (event.key === "Tab") {
      close();
    }
  });
  form.addEventListener("focusout", (event) => { if (!form.contains(event.relatedTarget)) close(); });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "/" || event.ctrlKey || event.metaKey || event.altKey) return;
    const target = event.target;
    if (target.closest && target.closest("input, textarea, select, [contenteditable], iframe")) return;
    event.preventDefault();
    input.focus();
    input.select();
  });

  // The search page lists every result for ?q=.
  const pageInput = document.getElementById("search-page-input");
  if (!pageInput) return;
  const pageList = document.getElementById("search-page-results");
  const pageStatus = document.getElementById("search-page-status");
  const show = async () => {
    const text = pageInput.value;
    if (!text.trim()) { pageList.replaceChildren(); pageStatus.textContent = "Type a name or a few words."; return; }
    let entries;
    try { entries = await TermiteSearch.load(root); } catch {
      pageStatus.textContent = "Search is unavailable: the index did not load.";
      return;
    }
    if (pageInput.value !== text) return;
    const { total, results } = TermiteSearch.run(entries, text, 100);
    pageList.replaceChildren(...results.map((entry) => {
      const item = document.createElement("li");
      const link = document.createElement("a");
      link.href = root + entry.url;
      link.textContent = entry.title;
      const kind = document.createElement("span");
      kind.className = "result-kind";
      kind.textContent = TermiteSearch.label(entry);
      item.append(link, kind);
      if (entry.text) {
        const excerpt = document.createElement("p");
        excerpt.textContent = entry.text;
        item.append(excerpt);
      }
      return item;
    }));
    const shown = total > results.length ? ` (showing the first ${results.length})` : "";
    pageStatus.textContent = total ? `${total} result${total === 1 ? "" : "s"} for “${text.trim()}”${shown}.`
      : `No results for “${text.trim()}”.`;
  };
  const initial = new URLSearchParams(window.location.search).get("q") || "";
  pageInput.value = initial;
  pageInput.closest("form").addEventListener("submit", (event) => {
    event.preventDefault();
    const url = new URL(window.location.href);
    url.searchParams.set("q", pageInput.value);
    history.replaceState(null, "", url);
    show();
  });
  pageInput.addEventListener("input", show);
  show();
  if (!initial) pageInput.focus();
});
