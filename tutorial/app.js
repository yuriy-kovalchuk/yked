// The yked tutorial: every key from the help (keys.js), each with a box to tick once tried.
// Started with `make tutorial`: ticks go to progress.json through serve.py; opened as a plain
// file, the browser keeps them instead.

"use strict";

const STORAGE_KEY = "yked-tutorial";
const served = location.protocol.startsWith("http");
let ticks = {};
let saving = null;

const $ = (id) => document.getElementById(id);
const idOf = (section, entry) => `${section.title} :: ${entry.keys.join(" ")}`;

function element(tag, attributes = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (name === "class") node.className = value;
    else node.setAttribute(name, value);
  }
  for (const child of children) {
    node.append(child instanceof Node ? child : document.createTextNode(child));
  }
  return node;
}

// Keys typed as the tests type them: `<Esc>`, `<C-r>`, `<lt>` for `<`, a space is the space
// bar. Runs of plain keys stay together in one chip.
function typedChips(typed) {
  const chips = [];
  let plain = "";
  const flush = () => {
    if (plain) chips.push(element("kbd", {}, plain));
    plain = "";
  };
  for (let i = 0; i < typed.length; i++) {
    const c = typed[i];
    const end = c === "<" ? typed.indexOf(">", i) : -1;
    if (end > i) {
      flush();
      const name = typed.slice(i + 1, end);
      chips.push(element("kbd", {}, keyName(name)));
      i = end;
    } else if (c === " ") {
      flush();
      chips.push(element("kbd", {}, "Space"));
    } else {
      plain += c;
    }
  }
  flush();
  return chips;
}

function keyName(name) {
  if (name === "lt") return "<";
  const modified = name.match(/^([CM])-(.+)$/);
  if (modified) return `${modified[1] === "C" ? "Ctrl" : "Alt"}+${modified[2].toUpperCase()}`;
  return name;
}

// A text with `|` marking the cursor, the char under it highlighted.
function markedText(marked) {
  const at = marked.indexOf("|");
  const text = at < 0 ? marked : marked.slice(0, at) + marked.slice(at + 1);
  const box = element("span", { class: "text" });
  if (at < 0) {
    box.append(text || " ");
    return box;
  }
  const under = text[at];
  box.append(text.slice(0, at));
  box.append(element("span", { class: "cursor" }, !under || under === "\n" ? " " : under));
  box.append(text.slice(at + (!under || under === "\n" ? 0 : 1)));
  return box;
}

// Hand-broken lines flow again; indented ones (tables) keep their layout.
function intro(lines) {
  const parts = [];
  let paragraph = [];
  let table = [];
  const flush = () => {
    if (paragraph.length) parts.push(element("p", {}, paragraph.join(" ")));
    if (table.length) parts.push(element("pre", {}, table.join("\n")));
    paragraph = [];
    table = [];
  };
  for (const line of lines) {
    if (!line) flush();
    else if (line.startsWith(" ")) {
      if (paragraph.length) flush();
      table.push(line);
    } else {
      if (table.length) flush();
      paragraph.push(line);
    }
  }
  flush();
  return parts;
}

function entryItem(section, entry) {
  const id = idOf(section, entry);
  const box = element("input", { type: "checkbox", class: "check", "aria-label": `Done: ${entry.keys.join(", ")}` });
  box.checked = Boolean(ticks[id]);
  box.addEventListener("change", () => {
    if (box.checked) ticks[id] = true;
    else delete ticks[id];
    save();
    render();
  });
  const keys = element("div", { class: "keys" });
  entry.keys.forEach((key) => keys.append(element("kbd", {}, key)));
  keys.append(element("span", { class: "what" }, entry.what));
  const item = element("li", { class: `entry${box.checked ? " done" : ""}` }, box, keys);
  if (entry.why) {
    const tryIt = element("div", { class: "try" }, element("div", { class: "why" }, entry.why));
    if (entry.steps) {
      tryIt.append(element("div", { class: "steps" }, entry.steps));
    } else {
      const demo = element("div", { class: "demo" }, markedText(entry.before));
      demo.append(element("span", { class: "arrow" }, "type"), ...typedChips(entry.typed));
      demo.append(element("span", { class: "arrow" }, "→"), markedText(entry.after));
      tryIt.append(demo);
    }
    item.append(tryIt);
  }
  return item;
}

function matches(entry, query) {
  if (!query) return true;
  const haystack = [...entry.keys, entry.what, entry.why || ""].join(" ").toLowerCase();
  return query.split(/\s+/).every((word) => haystack.includes(word));
}

function render() {
  const query = $("search").value.trim().toLowerCase();
  const hideDone = $("hide-done").checked;
  const sections = $("sections");
  const nav = $("nav");
  sections.replaceChildren();
  nav.replaceChildren();
  let total = 0;
  let done = 0;
  HELP.forEach((section, index) => {
    const ticked = section.entries.filter((entry) => ticks[idOf(section, entry)]).length;
    total += section.entries.length;
    done += ticked;
    const shown = section.entries.filter(
      (entry) => matches(entry, query) && !(hideDone && ticks[idOf(section, entry)]),
    );
    // a section of explanation only shows while nothing is filtered
    const explains = !section.entries.length && !query && !hideDone;
    if (!shown.length && !explains) return;
    const anchor = `section-${index}`;
    const complete = section.entries.length > 0 && ticked === section.entries.length;
    nav.append(
      element(
        "a",
        { href: `#${anchor}`, class: complete ? "complete" : "" },
        element("span", {}, section.title),
        element("span", { class: "n" }, section.entries.length ? `${ticked}/${section.entries.length}` : "read"),
      ),
    );
    const head = element("div", { class: "head" }, element("h2", {}, section.title));
    section.modes.forEach((mode) => head.append(element("span", { class: "mode" }, mode)));
    const bar = element("div", { class: "section-progress" }, element("div"));
    bar.firstChild.style.width = `${(100 * ticked) / (section.entries.length || 1)}%`;
    const card = element("section", { class: "card", id: anchor }, head, bar);
    if (section.intro.length) {
      const about = element("details", { class: "intro" }, element("summary", {}, "About this section"), ...intro(section.intro));
      about.open = explains;
      card.append(about);
    }
    const list = element("ul", { class: "entries" });
    shown.forEach((entry) => list.append(entryItem(section, entry)));
    card.append(list);
    sections.append(card);
  });
  if (!sections.children.length) {
    sections.append(element("div", { class: "card empty" }, hideDone && !query ? "All done. Nicely played." : "Nothing matches the filter."));
  }
  $("count").textContent = `${done} of ${total} tried`;
  $("progress").style.width = `${(100 * done) / total}%`;
}

async function load() {
  if (served) {
    try {
      const reply = await fetch("progress.json", { cache: "no-store" });
      if (reply.ok) {
        ticks = await reply.json();
        $("saved").textContent = "Progress is saved in tutorial/progress.json.";
        return;
      }
    } catch (error) {
      // the server is gone: fall back to the browser
    }
  }
  ticks = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}");
  $("saved").textContent = "Progress is saved in this browser. Run `make tutorial` to keep it in tutorial/progress.json.";
}

function save() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(ticks));
  if (!served) return;
  clearTimeout(saving);
  saving = setTimeout(() => {
    fetch("progress.json", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(ticks),
    }).catch(() => {
      $("saved").textContent = "Could not reach serve.py: progress is kept in this browser for now.";
    });
  }, 300);
}

$("search").addEventListener("input", render);
$("hide-done").addEventListener("change", render);
$("reset").addEventListener("click", () => {
  if (confirm("Untick every key?")) {
    ticks = {};
    save();
    render();
  }
});

load().then(render);
