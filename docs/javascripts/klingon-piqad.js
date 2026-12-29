(() => {
  "use strict";

  if (document.documentElement.lang !== "tlh") return;

  const glyphs = {
    a: 0xf8d0, b: 0xf8d1, ch: 0xf8d2, D: 0xf8d3, e: 0xf8d4,
    gh: 0xf8d5, H: 0xf8d6, I: 0xf8d7, j: 0xf8d8, l: 0xf8d9,
    m: 0xf8da, n: 0xf8db, ng: 0xf8dc, o: 0xf8dd, p: 0xf8de,
    q: 0xf8df, Q: 0xf8e0, r: 0xf8e1, S: 0xf8e2, t: 0xf8e3,
    tlh: 0xf8e4, u: 0xf8e5, v: 0xf8e6, w: 0xf8e7, y: 0xf8e8,
    "'": 0xf8e9, ",": 0xf8fd, ".": 0xf8fe,
    "0": 0xf8f0, "1": 0xf8f1, "2": 0xf8f2, "3": 0xf8f3, "4": 0xf8f4,
    "5": 0xf8f5, "6": 0xf8f6, "7": 0xf8f7, "8": 0xf8f8, "9": 0xf8f9
  };

  function transliterate(text) {
    return text.replace(/tlh|ch|gh|ng|[a-zA-Z0-9',.]/gi, (letter) => {
      const key = letter.length === 1 && "DHIQS".includes(letter)
        ? letter
        : letter.toLowerCase();
      const codePoint = glyphs[key];
      return codePoint ? String.fromCodePoint(codePoint) : letter;
    });
  }

  function convertTextNode(node) {
    const source = node.nodeValue;
    if (!source || !source.trim()) return;

    const span = document.createElement("span");
    span.className = "piqad-text";
    span.setAttribute("role", "img");
    span.setAttribute("aria-label", source);
    span.textContent = transliterate(source);
    node.parentNode.replaceChild(span, node);
  }

  function convert(root) {
    if (root.nodeType === Node.TEXT_NODE) {
      convertTextNode(root);
      return;
    }
    if (root.nodeType !== Node.ELEMENT_NODE && root.nodeType !== Node.DOCUMENT_FRAGMENT_NODE) return;

    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        const parent = node.parentElement;
        if (!parent || parent.closest("script, style, noscript, pre, code, textarea, svg, math, .piqad-text")) {
          return NodeFilter.FILTER_REJECT;
        }
        return node.nodeValue.trim() ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
      }
    });
    const nodes = [];
    while (walker.nextNode()) nodes.push(walker.currentNode);
    nodes.forEach(convertTextNode);
  }

  const romanization = new Map(Object.entries(glyphs).map(([letter, codePoint]) => [codePoint, letter]));

  function restoreCopiedText(event) {
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed || !event.clipboardData) return;

    const fragment = selection.getRangeAt(0).cloneContents();
    const copiedText = Array.from(fragment.textContent, (character) =>
      romanization.get(character.codePointAt(0)) || character
    ).join("");
    event.clipboardData.setData("text/plain", copiedText);
    event.preventDefault();
  }

  function start() {
    convert(document.body);
    document.addEventListener("copy", restoreCopiedText);
    new MutationObserver((records) => {
      records.forEach((record) => record.addedNodes.forEach(convert));
    }).observe(document.body, { childList: true, subtree: true });
    document.title = transliterate(document.title);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start, { once: true });
  } else {
    start();
  }
})();
