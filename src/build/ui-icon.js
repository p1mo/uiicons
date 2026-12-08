// Optional <ui-icon> element.
// uiicons can write this file for you (see "export" and "component" in the README).
// It fetches /uiicons/<name>.svg, which is the static export, not the Rust pack.

/*

  Example Usage:

  <ui-icon name="home"></ui-icon>
  <ui-icon name="settings" size="32px"></ui-icon>
  <ui-icon name="heart" color="fill" size="20px"></ui-icon>
  <ui-icon name="search" color="stroke" size="1.5rem"></ui-icon>

*/

class UiIconElement extends HTMLElement {
  static observedAttributes = ["name", "size", "color"];

  static cache = new Map();

  #requestId = 0;
  #abortController = null;

  connectedCallback() {
    this.style.display = "inline-flex";
    this.style.alignItems = "center";
    this.style.justifyContent = "center";
    this.setAttribute("aria-hidden", "true");

    this.render();
  }

  disconnectedCallback() {
    this.#abortController?.abort();
    this.#requestId++;
  }

  attributeChangedCallback(name, oldValue, newValue) {
    if (oldValue === newValue || !this.isConnected) return;
    this.render();
  }

  get iconName() {
    return this.getAttribute("name") || "__DEFAULT_NAME__";
  }

  get iconSize() {
    return this.getAttribute("size") || "__DEFAULT_SIZE__";
  }

  get iconColor() {
    return (this.getAttribute("color") || "__DEFAULT_COLOR__").toLowerCase();
  }

  async render() {
    const requestId = ++this.#requestId;

    this.#abortController?.abort();
    this.#abortController = new AbortController();

    const { signal } = this.#abortController;

    const name = this.iconName;
    const size = this.iconSize;
    const color = this.iconColor;

    this.style.width = size;
    this.style.height = size;

    try {
      const svg = await this.#loadIcon(name, signal);

      // Ignore outdated requests.
      if (requestId !== this.#requestId || !this.isConnected) {
        return;
      }

      const icon = svg.cloneNode(true);

      icon.setAttribute("width", "100%");
      icon.setAttribute("height", "100%");
      icon.setAttribute("aria-hidden", "true");
      icon.setAttribute("focusable", "false");

      if (color === "fill") {
        icon.style.fill = "currentColor";
        icon.style.stroke = "none";
      } else if (color === "stroke") {
        icon.style.fill = "none";
        icon.style.stroke = "currentColor";
      }

      this.replaceChildren(
        this.ownerDocument.importNode(icon, true)
      );
    } catch (error) {
      if (error.name === "AbortError") return;

      console.error(`[ui-icon] Failed to load "${name}"`, error);

      if (requestId === this.#requestId) {
        this.replaceChildren();
      }
    }
  }

  async #loadIcon(name, signal) {
    if (!/^[a-zA-Z0-9_-]+$/.test(name)) {
      throw new Error("Invalid icon name");
    }

    let promise = UiIconElement.cache.get(name);

    if (!promise) {
      promise = fetch(
        `/uiicons/${encodeURIComponent(name)}.svg`,
        { signal }
      )
        .then(response => {
          if (!response.ok) {
            throw new Error(`HTTP ${response.status}`);
          }

          return response.text();
        })
        .then(source => this.#parseSvg(source))
        .catch(error => {
          UiIconElement.cache.delete(name);
          throw error;
        });

      UiIconElement.cache.set(name, promise);
    }

    // Shared cache requests should not be aborted by individual elements.
    return promise;
  }

  #parseSvg(source) {
    const document = new DOMParser().parseFromString(
      source,
      "image/svg+xml"
    );

    const svg = document.documentElement;

    if (
      document.querySelector("parsererror") ||
      svg.localName !== "svg" ||
      svg.namespaceURI !== "http://www.w3.org/2000/svg"
    ) {
      throw new Error("Invalid SVG");
    }

    // Remove potentially dangerous elements.
    svg.querySelectorAll(
      "script, foreignObject, iframe, object, embed"
    ).forEach(element => element.remove());

    // Remove event handlers and dangerous URL references.
    svg.querySelectorAll("*").forEach(element => {
      for (const attr of [...element.attributes]) {
        const name = attr.name.toLowerCase();
        const value = attr.value.trim();

        if (name.startsWith("on")) {
          element.removeAttribute(attr.name);
        }

        if (
          ["href", "xlink:href"].includes(name) &&
          !value.startsWith("#")
        ) {
          element.removeAttribute(attr.name);
        }
      }
    });

    return svg;
  }
}

customElements.define("__ELEMENT__", UiIconElement);
