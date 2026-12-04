// Termite website: tabs, copy buttons and the screenshot lightbox. No dependencies.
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
