import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { existsSync } from "node:fs";

import { chromium } from "playwright-core";

import COMMON from "../../dev-app/i18n/common.ko.json";
import { stoodUp } from "./host";
import { KO, word } from "../words";
import { CONTEXT, FIRST, PICTURE } from "./stand-in";

import type { Browser, BrowserContext, Frame, Locator, Page } from "playwright-core";
import type { Host } from "./host";

// The project screens worked by hand over the dev host relaying to a stand-in of the service: what is saved,
// deleted and refused, and what the screens and the console owe each other. The tests share one stand-in and
// run in order. Skipped where the browser build is not on the machine.

const ready = existsSync(chromium.executablePath());

const HOST_MS = 900_000;
const TEST_MS = 120_000;
const FOLLOWS_MS = 30_000;
const PHONE = { width: 360, height: 780 };
const DESK = { width: 1280, height: 900 };

const say = (key: string): string => word(KO, key) as string;
// The name the stand-in's service announces for its documents, a kind with a tab of its own.
const DOCUMENTS = "Document";

let host: Host;
let browser: Browser;

// The room's own page is the receiver's and stands outside the dev host, so a still page stands in for it: one that
// navigates on its own would step the shared history the goals view keeps its chosen goal in. It says it takes a move
// as the console's embedded page does, and keeps every word the screen hands it.
const ROOM_PAGE = `<!doctype html><title>room</title><script>
  window.told = [];
  addEventListener("message", (event) => window.told.push(event.data));
  parent.postMessage({ kind: "bmo-embed-ready" }, location.origin);
</script>`;

async function withRoom(context: BrowserContext): Promise<BrowserContext> {
  await context.route(/\/rooms\/\d+/, (route) => route.fulfill({ contentType: "text/html", body: ROOM_PAGE }));
  return context;
}

const roomFrame = async (room: Locator): Promise<Frame> => (await (await room.elementHandle())!.contentFrame())!;
// Waits for the room's page to be told to go to `path`.
const toldToGo = async (frame: Frame, path: string): Promise<void> => {
  await frame.waitForFunction(
    (to) => (Reflect.get(window, "told") as { kind?: string; path?: string }[] | undefined)?.some((word) => word.kind === "bmo-embed-go" && word.path === to),
    path
  );
};

async function phone(): Promise<Page> {
  const context = await withRoom(await browser.newContext({ viewport: PHONE, hasTouch: true, isMobile: true }));
  const page = await context.newPage();
  page.setDefaultTimeout(FOLLOWS_MS);
  return page;
}

async function desk(): Promise<Page> {
  const context = await withRoom(await browser.newContext({ viewport: DESK }));
  const page = await context.newPage();
  page.setDefaultTimeout(FOLLOWS_MS);
  return page;
}

// A view of the project reached as a reader reaches it: its tab in the right panel, which a phone opens over the room
// by the panel key in the room's head first. A press is a finger's where the context takes touch and a pointer's elsewhere.
async function openView(page: Page, view: string): Promise<Locator> {
  // A context made for a phone takes touch; one made at a desk keeps the pointer.
  const finger = await page.evaluate(() => navigator.maxTouchPoints > 0);
  const tab = page.getByRole("tab", { name: view === "artifact" ? DOCUMENTS : say(`project.view.${view}`) });
  const opener = page.getByRole("button", { name: say("project.action.open_panel") });
  await tab.or(opener).first().waitFor();
  if (!(await tab.isVisible())) {
    if (finger) await opener.tap();
    else await opener.click();
  }
  await tab.scrollIntoViewIfNeeded();
  if (finger) await tab.tap();
  else await tab.click();
  for (let waited = 0; waited < FOLLOWS_MS && (await tab.getAttribute("aria-selected")) !== "true"; waited += 100) await page.waitForTimeout(100);
  expect(await tab.getAttribute("aria-selected")).toBe("true");
  return tab;
}

// An Escape that finds a list opened by a finger may spend itself on the list's own words before it
// closes the list, so the list is watched away rather than taken for one press to have ended it.
async function closeLists(page: Page): Promise<void> {
  for (let tries = 0; tries < 3 && (await page.locator('[role="listbox"]').count()) > 0; tries += 1) {
    await page.keyboard.press("Escape");
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

// A box read once it stands still: dialogs and lists arrive by a movement, and a box taken through
// it says where the animation stood rather than where the control stands.
async function settled(of: Locator): Promise<{ x: number; y: number; width: number; height: number } | null> {
  let previous: Awaited<ReturnType<Locator["boundingBox"]>> = null;
  for (let tries = 0; tries < 20; tries += 1) {
    const now = await of.boundingBox();
    if (now !== null && previous !== null && Math.abs(now.x - previous.x) < 0.5 && Math.abs(now.y - previous.y) < 0.5 && Math.abs(now.width - previous.width) < 0.5 && Math.abs(now.height - previous.height) < 0.5) return now;
    previous = now;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  return previous;
}

const checkLines = (page: Page): Locator => page.locator("[data-check-id]");
const checkLine = (page: Page, words: string): Locator => checkLines(page).filter({ hasText: words });
// The console's job rows stand in as the numbers they are handed.
const listed = (page: Page, ids: string): Promise<void> => page.locator(`[data-console-todo-rows="${ids}"]`).waitFor({ state: "attached" });

describe.skipIf(!ready)("the project screens", () => {
  beforeAll(async () => {
    host = await stoodUp();
    browser = await chromium.launch();
  }, HOST_MS);

  afterAll(async () => {
    await browser?.close();
    await host?.down();
  });

  test(
    "the list opens a project's room, and each view of the panel shows its own to the reader",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project`);

      // A phone's bare address stays the list, and opens no project of its own.
      const link = page.getByRole("link", { name: FIRST.name });
      await link.waitFor();
      expect(await page.locator("iframe").count()).toBe(0);
      const badge = link.locator("[data-unread]");
      await badge.waitFor();
      expect(await badge.innerText()).toBe("99+");
      expect(await link.getAttribute("aria-description")).toBe(say("project.aria.unread").replace("{count}", "120"));

      await link.tap();
      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal");
      expect(await link.count()).toBe(0);

      for (const view of ["notices", "goals"]) await openView(page, view);

      // An item stands as its source answered it for the reader, and a linked document is no row here.
      await openView(page, "items");
      const opening = page.getByRole("link", { name: "Spec note" });
      await opening.waitFor();
      expect(await opening.getAttribute("href")).toBe("/bmo/note/n1");
      await page.getByRole("link", { name: say("project.action.share") }).waitFor();
      await page.getByText(say("project.item.refused")).waitFor();
      await page.getByText(say("project.item.absent")).waitFor();
      expect(await page.getByRole("link", { name: "Launch memo" }).count()).toBe(0);

      // A kind's own tab holds what the project links of it and no other thing.
      await openView(page, "artifact");
      const memo = page.getByRole("link", { name: "Launch memo" });
      await memo.waitFor();
      expect(await memo.getAttribute("href")).toBe("/bmo/artifact/a1");
      expect(await page.locator("[data-kind-item]").count()).toBe(1);
      await opening.waitFor({ state: "detached" });

      for (const view of ["people", "settings", "overview"]) await openView(page, view);

      // The context is drawn from its markdown, with nothing in it that runs, and is edited as it was typed.
      const context = page.locator('section[aria-labelledby="project-context"]');
      await context.getByRole("heading", { level: 2, name: "Scope" }).waitFor();
      const plan = context.getByRole("link", { name: "the plan" });
      expect(await plan.getAttribute("href")).toBe("https://example.com/plan");
      expect(await plan.getAttribute("target")).toBe("_blank");
      expect(await plan.getAttribute("rel")).toBe("noopener noreferrer");
      expect(await context.locator("script, img").count()).toBe(0);
      expect(await context.locator('a[href^="javascript:"]').count()).toBe(0);
      expect(await page.evaluate(() => "attacked" in window)).toBe(false);
      await context.getByRole("button", { name: say("project.action.edit") }).tap();
      expect(await context.getByRole("textbox").inputValue()).toBe(CONTEXT);

      expect(await room.isVisible()).toBe(false);

      // The back gesture closes the panel, the room standing again; the panel's own key closes it the same way.
      await page.goBack();
      await room.waitFor();
      await openView(page, "items");
      await page.getByRole("button", { name: say("project.action.close_panel") }).tap();
      await room.waitFor();
      expect(page.url()).not.toContain("tab=");
      await page.getByLabel(say("project.action.back")).tap();
      await page.waitForURL(/\/project$/);
      await link.waitFor();
      await page.close();
    },
    TEST_MS
  );

  // A project stands by its face: the first letter of its name until a picture is put in its settings, then that
  // picture, on its row too without the page being loaded again.
  test(
    "a project's picture is put from its settings, drawn on its row, and deleted",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project`);
      const row = page.getByRole("link", { name: FIRST.name });
      const face = row.locator(":scope > :first-child");
      await row.waitFor();
      expect(await face.locator('[data-slot="fallback"]').innerText()).toBe(FIRST.name.slice(0, 1));
      expect(await row.locator("img").count()).toBe(0);

      await row.tap();
      await openView(page, "settings");
      const section = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.picture"), exact: true }) });
      const choose = section.getByRole("button", { name: say("project.action.choose_picture"), exact: true });
      const save = section.getByRole("button", { name: COMMON.action.save, exact: true });
      const remove = section.getByRole("button", { name: say("project.action.remove_picture"), exact: true });
      const pick = async (name: string, buffer: Buffer): Promise<void> => {
        const chooser = page.waitForEvent("filechooser");
        await choose.tap();
        await (await chooser).setFiles({ name, mimeType: "image/png", buffer });
        await save.waitFor();
      };
      const drawn = (of: Locator) => of.locator("img").evaluate((image: HTMLImageElement) => image.decode().then(() => image.getAttribute("src")));
      expect(await remove.count()).toBe(0);

      // A file the service reads as no picture is said so in the picture's own words, and stays picked.
      await pick("notes.png", Buffer.from("notes"));
      await save.tap();
      await page.getByText(say("project.message.not_a_picture")).waitFor();
      await section.getByRole("button", { name: COMMON.action.cancel, exact: true }).tap();
      await choose.waitFor();
      expect(await section.locator("img").count()).toBe(0);

      await pick("face.png", PICTURE);
      expect(await drawn(section)).toStartWith("blob:");
      await save.tap();
      await remove.waitFor();
      expect(host.pictures).toEqual([{ type: "image/png", bytes: PICTURE }]);
      expect(await drawn(section)).toContain(`/proxy/project/projects/${FIRST.id}/picture?v=`);

      await page.getByRole("button", { name: say("project.action.close_panel") }).tap();
      await page.getByLabel(say("project.action.back")).tap();
      await row.locator("img").waitFor();
      expect(await drawn(face)).toContain(`/proxy/project/projects/${FIRST.id}/picture?v=`);

      await row.tap();
      await openView(page, "settings");
      await remove.tap();
      await remove.waitFor({ state: "detached" });
      expect(await section.locator("img").count()).toBe(0);
      await page.getByRole("button", { name: say("project.action.close_panel") }).tap();
      await page.getByLabel(say("project.action.back")).tap();
      await face.locator('[data-slot="fallback"]').waitFor();
      await page.close();
    },
    TEST_MS
  );

  // The project's tags are a list in its settings (`docs/design.md`, 「Tags」): each made, changed and deleted there.
  test(
    "a tag is made, changed and deleted in the settings",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "settings");

      const section = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.tags"), exact: true }) });
      const add = section.getByRole("button", { name: say("project.action.new_tag"), exact: true });
      await section.getByText(say("project.message.no_tags")).waitFor();

      const dialog = page.getByRole("dialog", { name: say("project.action.new_tag") });
      const name = dialog.getByRole("textbox", { name: say("project.label.name") });
      const make = dialog.getByRole("button", { name: say("project.action.new_tag"), exact: true });
      const tone = (color: string) => dialog.getByRole("radio", { name: say(`project.color.${color}`), exact: true });

      await add.tap();
      await name.fill("tag red");
      // No colour is chosen for the reader, and a tag without one is not made.
      expect(await make.isDisabled()).toBe(true);
      await tone("red").tap();
      expect(await tone("red").getAttribute("aria-checked")).toBe("true");
      await dialog.getByRole("textbox", { name: say("project.label.description") }).fill("Goes on red work");
      await make.tap();
      await dialog.waitFor({ state: "hidden" });
      await section.getByRole("listitem").filter({ hasText: "tag red" }).waitFor();

      // A name another tag holds is refused under its field, and the form keeps what was written.
      await add.tap();
      await name.fill("TAG RED");
      await tone("sky").tap();
      await make.tap();
      await dialog.getByText(say("project.code.duplicate-tag")).waitFor();
      expect(await name.inputValue()).toBe("TAG RED");
      await name.fill("");
      await dialog.getByText(say("project.code.duplicate-tag")).waitFor({ state: "detached" });
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: COMMON.action.discard, exact: true }).tap();
      await dialog.waitFor({ state: "hidden" });

      const row = section.getByRole("listitem").filter({ hasText: "tag red" });
      await row.getByRole("button", { name: say("project.action.edit"), exact: true }).tap();
      const editor = page.getByRole("dialog", { name: say("project.action.edit") });
      const save = editor.getByRole("button", { name: COMMON.action.save, exact: true });
      await save.waitFor();
      expect(await save.isDisabled()).toBe(true);
      await editor.getByRole("textbox", { name: say("project.label.name") }).fill("urgent");
      await save.tap();
      await editor.waitFor({ state: "hidden" });

      const renamed = section.getByRole("listitem").filter({ hasText: "urgent" });
      await renamed.getByRole("button", { name: say("project.action.remove_tag"), exact: true }).tap();
      const question = page.getByRole("dialog", { name: say("project.question.remove_tag") });
      await question.getByRole("button", { name: say("project.action.remove_tag"), exact: true }).tap();
      // While the question stands the page under it answers to no role, so it is waited out first.
      await question.waitFor({ state: "hidden" });
      await renamed.waitFor({ state: "detached" });
      expect(await section.getByRole("listitem").count()).toBe(0);
      await page.close();
    },
    TEST_MS
  );

  // What waits on the project's people stands in its notices tab, counted on the tab: the question its job put to a
  // person, and the check left on a done item, which leaves once marked done.
  test(
    "the notices tab counts what waits, and a check marked done leaves it",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      const tab = await openView(page, "notices");
      expect(await tab.innerText()).toContain("2");

      await page.getByText("Which card goes first?").waitFor();
      const check = page.locator("[data-notice-check]").filter({ hasText: "Try the new sign-in form." });
      await check.waitFor();
      // No console offers the place questions are answered in here, so no answer key stands.
      expect(await page.getByRole("button", { name: say("project.action.answer") }).count()).toBe(0);

      await check.getByRole("button", { name: say("project.aria.check_done").replace("{id}", "101") }).tap();
      await check.waitFor({ state: "detached" });
      expect(host.checksDone).toEqual(["101"]);
      for (let waited = 0; waited < FOLLOWS_MS && (await tab.innerText()).includes("2"); waited += 100) await page.waitForTimeout(100);
      expect(await tab.innerText()).toContain("1");
      await page.close();
    },
    TEST_MS
  );

  test(
    "a worker's rest and settings are written from its row, and an agent added or taken off switches its role",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      // The row stands at rest as the service answered it, and a press writes this project's own rest.
      const declared = page.getByRole("listitem").filter({ hasText: "Shop hand" });
      await declared.waitFor();
      const rest = declared.getByRole("switch", { name: say("project.action.rest_of").replace("{name}", "Shop hand") });
      expect(await rest.getAttribute("aria-checked")).toBe("true");
      await rest.tap();
      await page.waitForFunction(() => document.querySelector("[data-worker-rest]")?.getAttribute("aria-checked") === "false");
      expect(host.rested).toEqual([{ rest: false }]);
      expect(await declared.getByRole("button", { name: say("project.action.take_off") }).count()).toBe(1);

      // A copy shows what this project set apart from the global seat, and a press puts one back.
      const copy = page.getByRole("listitem").filter({ hasText: "Lookout" });
      expect(await copy.getByText(say("project.override.heading")).count()).toBe(1);
      expect(await declared.getByText(say("project.override.heading")).count()).toBe(0);
      await copy.locator("[data-worker-follow]").filter({ hasText: say("project.override.setting.roads") }).tap();
      await page.waitForFunction(() => document.querySelectorAll("[data-worker-follow]").length === 1);
      expect(host.followed).toEqual([{ follow: ["roads"] }]);

      // Each role stands as the reader's own or the default one; a copy is marked default and is not taken off.
      const coder = page.locator('[data-role-line="coder"]');
      const scout = page.locator('[data-role-line="scout"]');
      await coder.getByText(say("project.seats.own"), { exact: true }).waitFor();
      await scout.getByText(say("project.seats.default"), { exact: true }).waitFor();
      await copy.getByText(say("project.mark.default"), { exact: true }).waitFor();
      expect(await copy.getByRole("button", { name: say("project.action.take_off") }).count()).toBe(0);
      expect(await declared.getByText(say("project.mark.default"), { exact: true }).count()).toBe(0);

      const section = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.workers"), exact: true }) });
      await section.getByRole("button", { name: say("project.label.role"), exact: true }).tap();
      await page.getByRole("option", { name: /Scout/ }).tap();
      await section.getByRole("button", { name: say("project.placeholder.model"), exact: true }).tap();
      await page.getByRole("option", { name: /model-a/ }).tap();
      await section.getByRole("button", { name: say("project.action.declare"), exact: true }).tap();
      await scout.getByText(say("project.seats.own"), { exact: true }).waitFor();

      const added = section.getByRole("listitem").filter({ hasText: "scout-new" });
      await added.getByRole("button", { name: say("project.action.take_off") }).tap();
      await added.waitFor({ state: "detached" });
      await scout.getByText(say("project.seats.default"), { exact: true }).waitFor();
      await page.close();
    },
    TEST_MS
  );

  test(
    "an issue is raised, worked, tagged and moved in the goals view, and a project made opens at once",
    async () => {
      const page = await phone();
      const tags = `${host.address}/proxy/project/projects/${FIRST.id}/tags`;
      const made = await page.request.post(tags, { data: { name: "hotfix", description: "", color: "red" } });
      const tag = (await made.json()) as { id: string };
      try {
        await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);
        await page.getByRole("textbox", { name: say("project.placeholder.issue") }).fill("Checkout breaks");
        await page.getByRole("button", { name: say("project.action.raise"), exact: true }).tap();

        const row = page.getByRole("listitem").filter({ hasText: "#1 Checkout breaks" });
        await row.getByRole("button", { name: /Checkout breaks/ }).tap();
        await row.getByRole("textbox", { name: say("project.placeholder.comment") }).fill("Seen on Visa");
        await row.getByRole("button", { name: say("project.action.comment"), exact: true }).tap();
        await row.getByText("Seen on Visa").waitFor();

        await row.getByRole("button", { name: say("project.issue_to.resolved"), exact: true }).tap();
        await row.getByText(say("project.issue_state.resolved"), { exact: true }).waitFor();

        const tagged = page.waitForResponse((answer) => answer.request().method() === "PATCH" && /\/issues\/[^/]+$/.test(answer.url()));
        await row.getByRole("button", { name: say("project.action.tags"), exact: true }).tap();
        await page.getByRole("option", { name: "hotfix" }).tap();
        await closeLists(page);
        await tagged;
        await page.reload();
        await row.locator(".bg-red-700", { hasText: "hotfix" }).waitFor();

        // Moved off its goal, the issue leaves the goal and stands under the row of no goal, counted with the job and
        // the to-do there.
        await row.getByRole("button", { name: say("project.action.move_goal") }).tap();
        await page.getByRole("menuitem", { name: say("project.label.no_goal") }).tap();
        await row.waitFor({ state: "detached" });
        await page.locator("[data-choice-sidebar-open]").tap();
        const none = page.locator('[data-choice-sidebar-list]:visible [data-choice-sidebar-row="none"]');
        await none.getByText(say("project.message.item_count").replace("{n}", "3")).waitFor();
        await none.tap();
        await page.getByText("#1 Checkout breaks").waitFor();

        await page.goto(`${host.address}/project`);
        await page.getByRole("button", { name: say("project.action.new") }).tap();
        const dialog = page.getByRole("dialog");
        await dialog.getByRole("textbox").first().fill("Second shop");
        await dialog.getByRole("button", { name: say("project.action.make") }).tap();
        await page.waitForURL(/\/project\/p2$/);
      } finally {
        await page.request.delete(`${tags}/${tag.id}`);
      }
      await page.close();
    },
    TEST_MS
  );

  test(
    "a service that refuses a search is named, and a thing of another kind is found by words and linked",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "items");
      await page.getByRole("button", { name: say("project.action.link") }).first().tap();
      const dialog = page.getByRole("dialog", { name: say("project.title_link") });
      // A document is not a kind to link here.
      expect(await dialog.getByRole("radio", { name: DOCUMENTS }).count()).toBe(0);

      // The drive answers and will not search for this reader, said in the words that tell a refusal from a silence.
      await dialog.getByRole("radio", { name: "Drive file" }).tap();
      const refused = say("project.message.source_refused").replace("{service}", "Drive");
      await dialog.getByText(refused).waitFor();

      await dialog.getByRole("radio", { name: "Note" }).tap();
      await dialog.getByText(refused).waitFor({ state: "detached" });
      await dialog.getByRole("button", { name: say("project.label.thing"), exact: true }).tap();
      await page.getByRole("combobox").last().fill("launch");
      await page.getByRole("option", { name: "Launch plan" }).tap();
      await dialog.getByRole("button", { name: say("project.action.link"), exact: true }).tap();
      await dialog.waitFor({ state: "hidden" });
      expect(host.linked).toContainEqual(expect.objectContaining({ source: "note", kind: "note", ref: "n2" }));
      await page.close();
    },
    TEST_MS
  );

  test(
    "at a desk a refused last-talked read opens no project, a read one opens it, and leaving the screen stays left",
    async () => {
      const page = await desk();
      host.refuseLastTalked(true);
      try {
        await page.goto(`${host.address}/project`);
        await page.getByText(say("project.code.forbidden")).waitFor();
        expect(new URL(page.url()).pathname).toBe("/bmo/project");
      } finally {
        host.refuseLastTalked(false);
      }

      const before = host.lastTalkedAsked();
      await page.goto(`${host.address}/project`);
      await page.waitForURL(new RegExp(`/project/${FIRST.id}$`));
      expect(host.lastTalkedAsked()).toBeGreaterThan(before);
      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal");
      expect(await page.getByRole("link", { name: FIRST.name }).getAttribute("aria-current")).toBe("page");
      // The panel stands open, so no key opens it, and the room is no tab of its own.
      expect(await page.getByRole("button", { name: say("project.action.open_panel") }).count()).toBe(0);
      expect(await page.getByRole("tab", { name: say("project.view.chat") }).count()).toBe(0);

      await openView(page, "items");
      await page.getByText("Spec note").waitFor();

      const asked = host.lastTalkedAsked();
      await page.evaluate(() => {
        document.documentElement.dataset.stayed = "yes";
      });
      await page.getByRole("link", { name: "another screen" }).click();
      await page.getByText("Another screen of the dev host.").waitFor();
      // The stand-in's event stream stays open, so the page is given a moment instead of waiting for idle.
      await page.waitForTimeout(500);

      expect(new URL(page.url()).pathname).toBe("/bmo/elsewhere");
      expect(await page.evaluate(() => document.documentElement.dataset.stayed)).toBe("yes");
      expect(host.lastTalkedAsked()).toBe(asked);
      await page.context().close();
    },
    TEST_MS
  );

  test(
    "a console that lends its side panel draws the tabs, and on a phone the room's back button returns to the list",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?console-panel`);
      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      const panel = page.locator("[data-console-panel]");
      await panel.getByRole("tab").first().waitFor();
      expect(await panel.getByRole("tab").count()).toBe(7);
      expect(await page.locator("[data-project-panel]").count()).toBe(0);
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal&back=1");
      expect(await page.getByLabel(say("project.action.back")).count()).toBe(0);
      expect(await page.locator("[data-panel-open]").count()).toBe(0);

      await panel.getByRole("tab", { name: new RegExp(DOCUMENTS) }).tap();
      const memo = panel.getByRole("link", { name: "Launch memo" });
      await memo.waitFor();
      expect(await memo.getAttribute("data-opens-side")).toBe("");

      const frame = await roomFrame(room);
      await frame.waitForURL(/embed=1&color=teal&back=1$/);
      await frame.evaluate(() => window.parent.postMessage({ kind: "bmo-room-back" }, window.location.origin));
      await page.waitForURL(/\/project$/);
      await page.getByRole("link", { name: FIRST.name }).waitFor();
      await page.context().close();
    },
    TEST_MS
  );

  // The room's frame is kept across a switch: the console's page in it is told where to go, and a page not yet
  // listening is loaded at the new address instead.
  test(
    "another project of the list takes the room in the same frame",
    async () => {
      const page = await desk();
      const made = await page.request.post(`${host.address}/proxy/project/projects`, { data: { name: "Other venture" } });
      const other = (await made.json()) as { id: string; room: string };
      const theirs = `/rooms/${other.room}?embed=1&color=teal`;
      await page.goto(`${host.address}/project/${FIRST.id}`);
      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      const frame = await roomFrame(room);
      // The first word of its readiness is answered with where the screen already stands.
      await toldToGo(frame, "/rooms/77?embed=1&color=teal");
      const steps = await page.evaluate(() => history.length);

      await page.getByRole("link", { name: "Other venture" }).click();
      await toldToGo(frame, theirs);
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal");
      // The one step is the chosen project's own.
      expect(await page.evaluate(() => history.length)).toBe(steps + 1);

      const held = Promise.withResolvers<void>();
      await page.route(/\/rooms\/77\?/, async (route) => {
        await held.promise;
        await route.fallback().catch(() => {});
      });
      try {
        await page.goto(`${host.address}/project/${FIRST.id}`, { waitUntil: "commit" });
        await room.waitFor({ state: "attached" });
        const arrived = page.waitForRequest((request) => request.url().endsWith(`/bmo${theirs}`));
        await page.getByRole("link", { name: "Other venture" }).click();
        await arrived;
      } finally {
        held.resolve();
      }
      await page.context().close();
    },
    TEST_MS
  );

  test(
    "the goals view keeps the goal chosen in the address, and saves a goal's state and a goal added",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);
      const list = page.locator("[data-choice-sidebar-list]");
      const chosen = (goal: string) => list.locator(`[data-choice-sidebar-row="${goal}"][aria-current="page"]`);
      await chosen("g1").waitFor();
      // The console's rows are handed the numbers of the goal's jobs.
      await listed(page, "101,102");

      // The done group stands shut until the head of the list opens it, and the way back returns to the goal left.
      await list.getByText("Legacy shut").waitFor({ state: "hidden" });
      await list.getByRole("button", { name: say("project.action.unfold_done").replace("{n}", "1") }).click();
      await list.locator('[data-choice-sidebar-row="g2"]').click();
      await chosen("g2").waitFor();
      expect(page.url()).toContain("goal=g2");
      await page.goBack();
      await chosen("g1").waitFor();
      expect(page.url()).toContain("goal=g1");

      // The whole project shows every job, the done goals' among them.
      await list.locator('[data-choice-sidebar-row="all"]').click();
      await chosen("all").waitFor();
      expect(page.url()).toContain("goal=all");
      await listed(page, "101,102,103,104");
      await page.goBack();
      await chosen("g1").waitFor();

      await page.getByRole("button", { name: say("project.goal_state.active") }).click();
      await page.getByRole("menuitem", { name: say("project.goal_state.planned") }).click();
      await page.getByRole("button", { name: say("project.goal_state.planned") }).waitFor();
      expect(host.states.at(-1)).toEqual({ id: "g1", state: "planned" });

      await list.getByRole("button", { name: say("project.action.new_goal") }).click();
      const dialog = page.getByRole("dialog", { name: say("project.action.new_goal") });
      await dialog.getByRole("textbox", { name: say("project.label.title") }).fill("Beta");
      await dialog.getByRole("button", { name: say("project.action.new_goal") }).click();
      await dialog.waitFor({ state: "hidden" });
      expect(host.created).toEqual([expect.objectContaining({ title: "Beta", state: "planned" })]);
      const added = (host.created[0] as { id: string }).id;
      await chosen(added).waitFor();
      expect(page.url()).toContain(`goal=${added}`);
      await page.close();
    },
    TEST_MS
  );

  test(
    "a job raised under a goal carries the role and model chosen from what the service offers",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);
      await page.getByRole("button", { name: say("project.action.new_job") }).tap();
      const dialog = page.getByRole("dialog", { name: say("project.title_job") });
      await dialog.getByRole("textbox", { name: say("project.label.title") }).fill("Refunds");
      await dialog.getByRole("textbox", { name: say("project.label.goal_job") }).fill("Refund a card");
      await dialog.getByRole("textbox", { name: say("project.label.background_job") }).fill("Customers ask for it");

      const role = dialog.getByRole("button", { name: say("project.label.role"), exact: true });
      const model = dialog.getByRole("button", { name: say("project.label.model"), exact: true });
      await role.tap();
      await page.getByRole("option", { name: /Coder/ }).waitFor();
      await page.getByRole("option", { name: /Coder/ }).tap();
      await model.tap();
      await page.getByRole("option", { name: /model-a/ }).tap();
      await dialog.getByRole("button", { name: say("project.action.new_job"), exact: true }).tap();
      await dialog.waitFor({ state: "hidden" });
      expect(host.raisedTodo).toEqual([expect.objectContaining({ title: "Refunds", goalText: "Refund a card", background: "Customers ask for it", role: "coder", model: "model-a", goal: "g1" })]);
      await page.close();
    },
    TEST_MS
  );

  // A to-do is a line of the project's own checklist: written, ticked, dragged by a finger and deleted, it is kept
  // across a reload and asks the queue for nothing.
  test(
    "a to-do is added, ticked, moved and deleted on the goal's checklist, and raises no job",
    async () => {
      const page = await phone();
      const raised = host.raisedTodo.length;
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g2`);
      await page.getByText(say("project.message.no_goal_todos")).waitFor();
      // The answer to a write of a line, awaited so a reload reads what was written.
      const answered = (method: string) => page.waitForResponse((response) => response.request().method() === method && /\/checklist(\/|$)/.test(response.url()));

      const field = page.getByRole("textbox", { name: say("project.placeholder.todo") });
      for (const words of ["Call the bank", "Pack the boxes"]) {
        await field.fill(words);
        await page.getByRole("button", { name: say("project.action.new_todo") }).tap();
        await checkLine(page, words).waitFor();
        expect(await field.inputValue()).toBe("");
      }

      const box = page.getByRole("checkbox", { name: "Call the bank" });
      let saved = answered("PATCH");
      await box.tap();
      await saved;
      expect(await box.getAttribute("aria-checked")).toBe("true");

      // The second line is carried over the first by its handle, picked up by a held finger.
      const handle = checkLine(page, "Pack the boxes").locator("[data-sortable-handle]");
      await handle.scrollIntoViewIfNeeded();
      const from = (await settled(handle))!;
      const over = (await settled(checkLine(page, "Call the bank")))!;
      const finger = await page.context().newCDPSession(page);
      const x = from.x + from.width / 2;
      const touch = (type: "touchStart" | "touchMove" | "touchEnd", y?: number) => finger.send("Input.dispatchTouchEvent", { type, touchPoints: y === undefined ? [] : [{ x, y }] });
      await touch("touchStart", from.y + from.height / 2);
      await page.locator("[data-sortable-carried]").waitFor();
      await touch("touchMove", over.y + over.height);
      await touch("touchMove", over.y + 4);
      saved = answered("PATCH");
      await touch("touchEnd");
      await saved;

      await page.reload();
      await checkLine(page, "Call the bank").waitFor();
      expect(await checkLines(page).allInnerTexts()).toEqual(["Pack the boxes", "Call the bank"]);
      expect(await box.getAttribute("aria-checked")).toBe("true");

      saved = answered("DELETE");
      await checkLine(page, "Pack the boxes").getByRole("button", { name: say("project.action.delete") }).tap();
      await saved;
      await checkLine(page, "Pack the boxes").waitFor({ state: "detached" });
      await page.reload();
      await checkLine(page, "Call the bank").waitFor();
      expect(await checkLines(page).count()).toBe(1);
      expect(host.raisedTodo.length).toBe(raised);
      await page.close();
    },
    TEST_MS
  );

  // The supervisors of the project's room (docs/design.md, 「The console surface」): one picked from the list of
  // the reader's own comes in under its owner's name, and its row's own key takes it out.
  test(
    "a supervisor is brought into the room from the list and taken out on its row",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      const heading = page.getByRole("heading", { name: say("project.heading.supervisors"), exact: true });
      const section = page.locator("section", { has: heading });
      await section.getByRole("listitem").filter({ hasText: "Mel's helper" }).waitFor();

      await section.getByRole("button", { name: say("project.placeholder.supervisor") }).tap();
      const option = page.getByRole("option", { name: /Team helper/ });
      await option.waitFor();
      // The supervisor already in the room is not offered again.
      expect(await page.getByRole("option", { name: /Mel's helper/ }).count()).toBe(0);
      await option.tap();
      await section.getByRole("button", { name: say("project.action.bring_supervisor"), exact: true }).tap();

      const brought = section.getByRole("listitem").filter({ hasText: "Team helper" });
      await brought.waitFor();
      expect(await brought.getByText("Development").count()).toBe(1);
      expect(host.supervisorCalls).toEqual([{ brought: "team10" }]);

      await brought.getByRole("button", { name: say("project.action.take_out") }).tap();
      await brought.waitFor({ state: "detached" });
      expect(host.supervisorCalls).toEqual([{ brought: "team10" }, { takenOut: "team10" }]);

      await page.close();
    },
    TEST_MS
  );
  test(
    "a project's own supervisor is made, and deleted only once its memory's loss is confirmed",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");
      const section = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.supervisors"), exact: true }) });
      const before = host.supervisorCalls.length;

      await section.getByRole("button", { name: say("project.action.new_own_supervisor"), exact: true }).click();
      const dialog = page.getByRole("dialog", { name: say("project.title_own_supervisor") });
      await dialog.getByRole("textbox", { name: say("project.label.name") }).fill("Shop keeper");
      await dialog.getByRole("button", { name: say("project.setting.model") }).click();
      await page.getByRole("option", { name: "acme · large", exact: true }).click();
      await dialog.getByRole("button", { name: say("project.action.make"), exact: true }).click();
      const made = section.getByRole("listitem").filter({ hasText: "Shop keeper" });
      await made.waitFor();
      expect(host.supervisorCalls.slice(before)).toEqual([{ made: { label: "Shop keeper", provider: "acme", model: "large", effort: null } }]);

      const remove = made.getByRole("button", { name: say("project.action.delete"), exact: true });
      const question = page.getByRole("dialog", { name: say("project.question.delete_supervisor") });
      await remove.click();
      await question.getByText(say("project.question.delete_supervisor_effect")).waitFor();
      await page.keyboard.press("Escape");
      await question.waitFor({ state: "hidden" });
      expect(host.supervisorCalls.length).toBe(before + 1);

      await remove.click();
      await question.getByRole("button", { name: say("project.action.delete"), exact: true }).click();
      await made.waitFor({ state: "detached" });
      expect(host.supervisorCalls.at(-1)).toEqual({ deleted: "room-1" });

      await page.context().close();
    },
    TEST_MS
  );

  test(
    "what a project owns is changed by those who may edit it, and a job names the pipeline it runs",
    async () => {
      const page = await desk();
      const section = (name: string) => page.locator("section", { has: page.getByRole("heading", { name: say(`project.heading.${name}`), exact: true }) });
      const pipelines = section("pipelines");
      const edit = pipelines.getByRole("button", { name: say("project.action.edit"), exact: true });
      const remove = pipelines.getByRole("button", { name: say("project.action.delete"), exact: true });
      const chosen = pipelines.getByLabel(say("project.label.default_pipeline"), { exact: true });
      const settings = async (query = ""): Promise<void> => {
        await page.goto(`${host.address}/project/${FIRST.id}${query}`);
        await openView(page, "settings");
        await page.locator(`[data-owner-panel="project:${FIRST.id}"]`).waitFor();
      };
      try {
        await settings();
        await chosen.click();
        await page.getByRole("option", { name: "own-flow", exact: true }).click();
        await pipelines.getByText(say("project.label.default_mark"), { exact: true }).waitFor();
        // The default is not deleted, so the shared one is chosen again first.
        await chosen.click();
        await page.getByRole("option", { name: say("project.label.shared_default"), exact: true }).click();
        await pipelines.getByText(say("project.label.default_mark"), { exact: true }).waitFor({ state: "detached" });
        // A shared one is copied in the editor and never deleted.
        expect(await remove.count()).toBe(1);
        await pipelines.getByRole("button", { name: say("project.action.copy"), exact: true }).click();
        expect(await page.locator('[data-console-editor="pipeline"]').innerText()).toBe("shared-flow");
        await page.keyboard.press("Escape");
        await remove.click();
        await page.getByRole("dialog").getByRole("button", { name: say("project.action.delete"), exact: true }).click();
        await remove.waitFor({ state: "detached" });
        expect(host.ownedWrites).toEqual([
          { method: "PATCH", path: "/pipelines", body: { default: "own-flow" } },
          { method: "PATCH", path: "/pipelines", body: { default: null } },
          { method: "DELETE", path: "/pipelines/own-flow", body: null }
        ]);

        await openView(page, "goals");
        await page.getByRole("button", { name: say("project.action.new_job") }).click();
        const dialog = page.getByRole("dialog", { name: say("project.title_job") });
        await dialog.getByRole("textbox", { name: say("project.label.title") }).fill("Ship it");
        await dialog.getByRole("textbox", { name: say("project.label.goal_job") }).fill("All of it.");
        await dialog.getByLabel(say("project.label.pipeline"), { exact: true }).click();
        await page.getByRole("option", { name: "shared-flow", exact: true }).click();
        await dialog.getByRole("button", { name: say("project.action.new_job"), exact: true }).click();
        await dialog.waitFor({ state: "hidden" });
        expect((host.raisedTodo.at(-1) as { pipeline?: string }).pipeline).toBe("shared-flow");

        // Under no console that lends the editors, nothing is made or edited here.
        await settings("?no-editors");
        expect(await edit.count()).toBe(0);

        FIRST.access = "read";
        await settings();
        expect(await edit.count()).toBe(0);
        // Another service's panel is told that this reader changes nothing.
        expect(await page.locator("[data-owner-panel]").getAttribute("data-editable")).toBe("false");
        expect(await chosen.isDisabled()).toBe(true);

        host.stopPipelines(true);
        await settings();
        await pipelines.getByText(say("project.message.owned_failed"), { exact: true }).waitFor();

        FIRST.offers = { pipelines: false };
        await settings();
        expect(await pipelines.count()).toBe(0);
      } finally {
        FIRST.access = "owner";
        FIRST.offers = { pipelines: true };
        host.stopPipelines(false);
        await page.context().close();
      }
    },
    TEST_MS
  );
});
