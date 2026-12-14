import DOMPurify from "dompurify";
import { marked } from "marked";

// A project's description and context, written in markdown by a member or an agent, as markup a screen lays into a
// `markdown` container (bmo-ui's `docs/boundary.md`, the rendered text): GitHub's flavour with a line break kept where
// it was typed, every tag and attribute a script could ride on taken out, every link opening apart from the console,
// and no picture: one fetched from an address the writer names would tell them when and from where the text was read.

const purifier = typeof window === "undefined" ? null : DOMPurify(window);

purifier?.addHook("afterSanitizeAttributes", (node) => {
  if (node.tagName === "A") {
    node.setAttribute("target", "_blank");
    node.setAttribute("rel", "noopener noreferrer");
  }
});

/** The markup of a markdown body, safe to lay into the page. */
export function markdownHtml(body: string): string {
  const html = marked.parse(body, { gfm: true, breaks: true, async: false });

  return purifier === null ? "" : purifier.sanitize(html, { FORBID_TAGS: ["style", "form", "input", "button", "textarea", "select", "img", "picture", "source", "video", "audio"] });
}
