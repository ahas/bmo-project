import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { existsSync } from "node:fs";

import { chromium } from "playwright-core";

import COMMON from "../../dev-app/i18n/common.ko.json";
import { stoodUp } from "./host";
import { KO, word } from "../words";
import { CONTEXT, FIRST, PICTURE, SHARED } from "./stand-in";

import type { Browser, BrowserContext, Frame, Locator, Page } from "playwright-core";
import type { Host } from "./host";

// The project screens worked by hand at a phone's width (`docs/design.md`, 「The console surface」), over the dev host
// relaying to a stand-in of the service: a project's row stands by its face, the picture put and deleted in its
// settings and drawn on the row, a file that is no picture said so; a tag is made, changed and deleted in the
// settings, its name readable on its colour; the list opens a project's room, and at a desk the bare address opens the
// project last talked in, the list left of the room and the panel right of it, and leaving the screen for another
// page stays there without asking again for the last-talked project; a project chosen in the list stands from
// its row while it is read, its room moved in the same frame; a project made from the list's create
// key opens at once; the panel's tabs, standing in the room's place on a phone, each reach a view, a console that
// lends its side panel drawing them instead at every width, with no head over the room, the room asked for its back
// button on a phone and its press returning to the list, and a document marked to open in that panel; the notices count what waits and a check marked done leaves; the artifacts list the
// project's documents alone; an item stands as its source answered
// it, its title opening it and one the reader may not open saying so; a worker's own rest switch stands on its row
// and writes this project's rest on a press; each role stands as default or own, a copy marked default, and an agent
// added or taken off switches it; an issue is raised, worked and moved in the goals view, and a to-do is added,
// ticked, dragged and deleted on a goal's checklist, raising no job. A press
// is made as a finger makes it, so a press on something another element stands over fails. A dialog closes at once
// untouched or changed back to what it opened with, and asks before a change is thrown away, the change kept where
// the question is turned down. A field's own explanation stands under its control, a role's list shows no line
// under a name, a service that refuses a search is named in the picker, which stands for another kind, and the
// people view draws each person by face, name and organisation with every pick list kept to its field; and the goals
// view opens on a goal with its progress, keeps the goal chosen in the address so the way back returns to it, shuts
// its done group until it is opened, ends its list with the items of no goal, sets a goal's state on the goal and
// adds one from the head of the list, and each of its searches folds to the layer's button where its own place is
// too narrow for a box. The people view stands the room's supervisors above its agents, brings any
// supervisor in from its list and takes one out on its row, and the settings hold no room section of their own. At a
// desk's width and a phone's alike the people view scrolls nothing sideways, keeps its supervisors' add at the right
// end of a row the list stretches across, stands a supervisor's name and owner whole and centres an empty list's line.
// Row titles and section headings stand at the console's small size. Skipped where the browser build is not on the
// machine.

const ready = existsSync(chromium.executablePath());

const HOST_MS = 900_000;
const TEST_MS = 120_000;
const FOLLOWS_MS = 30_000;
const PHONE = { width: 360, height: 780 };
const DESK = { width: 1280, height: 900 };

const say = (key: string): string => word(KO, key) as string;

// A goal's due day is reached by the words the pack gives it, with only the figure filled in.
const dueLeft = new RegExp(say("project.due.left").replace("{n}", "[\\d,]+"));

// The words a search stands under: the box's own, and the layer's button's, which the pack builds from the noun for
// what is searched. Where the search's own place is too narrow for a box only the button stands, and the field is
// reached by a press (`bmo-ux-design-rules`, controls.md 「Search」).
const SEARCH_BOX = say("project.placeholder.search");
const searchNamed = (noun: string): string => COMMON.aria.search_named.replace("{name}", noun);
const ITEMS_BUTTON = searchNamed(say("project.view.items"));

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

// At a desk's width the goals list stands beside its body behind one edge, with no drawer over either. The width
// may be given: the room a search is left with is read off its own place, so a narrower desk is another answer.
async function desk(viewport: { width: number; height: number } = DESK): Promise<Page> {
  const context = await withRoom(await browser.newContext({ viewport }));
  const page = await context.newPage();
  page.setDefaultTimeout(FOLLOWS_MS);
  return page;
}

// A view of the project reached as a reader reaches it: its tab in the right panel, which a phone opens over the room
// by the panel key in the room's head first. A press is a finger's where the context takes touch and a pointer's elsewhere.
async function openView(page: Page, view: string): Promise<Locator> {
  // A context made for a phone takes touch; one made at a desk keeps the pointer whatever width it is narrowed to.
  const finger = await page.evaluate(() => navigator.maxTouchPoints > 0);
  const tab = page.getByRole("tab", { name: say(`project.view.${view}`) });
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

const fontSize = (of: Locator): Promise<string> => of.evaluate((element) => getComputedStyle(element).fontSize);

const checkLines = (page: Page): Locator => page.locator("[data-check-id]");
const checkLine = (page: Page, words: string): Locator => checkLines(page).filter({ hasText: words });
const titled = (row: Locator, title: string): Locator => row.getByText(title, { exact: true });
// The console's job rows stand in as the numbers they are handed.
const listed = (page: Page, ids: string): Promise<void> => page.locator(`[data-console-todo-rows="${ids}"]`).waitFor({ state: "attached" });

// The items' search field, dropped open where the search's own place is too narrow for a box. A press is made as the
// context makes one, and the field is opened again after a press elsewhere has watched it away, so the words typed
// stand whatever kind or view the test moved to in between.
async function itemsField(page: Page): Promise<Locator> {
  const finger = await page.evaluate(() => navigator.maxTouchPoints > 0);
  const field = page.getByRole("textbox", { name: SEARCH_BOX, exact: true }).or(page.getByRole("textbox", { name: ITEMS_BUTTON, exact: true })).first();

  if ((await field.count()) === 0) {
    const button = page.getByRole("button", { name: ITEMS_BUTTON, exact: true });
    if (finger) await button.tap();
    else await button.click();
    await field.waitFor();
  }

  return field;
}

describe.skipIf(!ready)("the project screens on a phone", () => {
  beforeAll(async () => {
    host = await stoodUp();
    browser = await chromium.launch();
  }, HOST_MS);

  afterAll(async () => {
    await browser?.close();
    await host?.down();
  });

  test(
    "the list opens a project's room, and its views are each reached in the panel",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project`);

      // A phone's bare address stays the list, and opens no project of its own.
      const link = page.getByRole("link", { name: FIRST.name });
      await link.waitFor();
      expect(await page.locator("iframe").count()).toBe(0);
      expect(await fontSize(link.getByText(FIRST.name, { exact: true }))).toBe("14px");
      // The room's unread count stands at the row's end, inside the phone's width.
      const badge = link.locator("[data-unread]");
      await badge.waitFor();
      expect(await badge.innerText()).toBe("99+");
      expect(await link.getAttribute("aria-description")).toBe(say("project.aria.unread").replace("{count}", "120"));
      const mark = (await badge.boundingBox())!;
      expect(mark.x + mark.width).toBeLessThanOrEqual(PHONE.width);

      await link.tap();
      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal");
      // The room fills the phone, the list gone and the way back to it in the room's head.
      expect(await link.count()).toBe(0);
      expect(Math.round((await room.boundingBox())!.width)).toBe(PHONE.width);

      for (const view of ["notices", "goals", "items", "artifacts", "people", "settings", "overview"]) await openView(page, view);
      await page.getByText("We build a shop.").waitFor();
      expect(await fontSize(page.getByRole("heading", { name: say("project.heading.context"), exact: true }))).toBe("14px");
      // A heading written in the context stands only a little over its 14px words.
      expect(await fontSize(page.getByRole("heading", { name: "Scope", exact: true }))).toBe("15.4px");
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
      // The panel stands in the room's place, the phone's width whole, and the room is kept behind it.
      const panel = (await page.locator("[data-project-panel]").boundingBox())!;
      expect(Math.round(panel.x)).toBe(0);
      expect(Math.round(panel.width)).toBe(PHONE.width);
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

  test(
    "on a phone a project tapped in the list stands from its row, and the read that follows draws nothing anew",
    async () => {
      const page = await phone();
      const held = Promise.withResolvers<void>();
      await page.route(
        (url) => url.pathname.endsWith(`/projects/${FIRST.id}`),
        async (route) => {
          await held.promise;
          await route.fulfill({ json: { ...FIRST, description: "Read since." } });
        }
      );
      let contextReads = 0;
      page.on("request", (request) => {
        if (request.url().endsWith(`/projects/${FIRST.id}/context`)) contextReads += 1;
      });
      await page.goto(`${host.address}/project`);
      try {
        await page.getByRole("link", { name: FIRST.name }).tap();
        await page.locator(`iframe[title="${say("project.view.chat")}"]`).waitFor();
        await openView(page, "overview");
        await page.getByText("We build a shop.").waitFor();
        expect(await page.locator("[data-project-loading]").count()).toBe(0);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
      } finally {
        held.resolve();
      }
      await page.getByText("Read since.").waitFor();
      expect(contextReads).toBe(1);
      await page.context().close();
    },
    TEST_MS
  );

  test(
    "a row shows the reader's role only on a project they do not own",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project`);
      const shared = page.getByRole("link", { name: SHARED.name });
      await shared.getByText(say("project.permission.edit"), { exact: true }).waitFor();
      const own = page.getByRole("link", { name: FIRST.name });
      expect(await own.getByText(say("project.permission.owner"), { exact: true }).count()).toBe(0);
      await page.context().close();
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
      // The letter stands white on the project's own colour.
      const drawnAs = await face.evaluate((circle: HTMLElement) => {
        const probe = document.body.appendChild(document.createElement("i"));
        probe.style.backgroundColor = "var(--color-teal-700)";
        const teal = getComputedStyle(probe).backgroundColor;
        probe.remove();
        return { teal, circle: getComputedStyle(circle).backgroundColor, letter: getComputedStyle(circle.querySelector('[data-slot="fallback"]')!).color };
      });
      expect(drawnAs.teal).not.toBe("rgba(0, 0, 0, 0)");
      expect(drawnAs.circle).toBe(drawnAs.teal);
      expect(drawnAs.letter).toBe("rgb(255, 255, 255)");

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
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);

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

  // The project's tags are a list in its settings (`docs/design.md`, 「Tags」): each made, changed and deleted there,
  // drawn on its colour, whose name reads against it in either theme.
  test(
    "a tag is made, changed and deleted in the settings, its name readable on its colour",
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
      const colors = ["red", "orange", "amber", "emerald", "teal", "sky", "violet", "pink"];

      for (const color of colors) {
        await add.tap();
        await name.fill(`tag ${color}`);
        // No colour is chosen for the reader, and a tag without one is not made.
        expect(await make.isDisabled()).toBe(true);
        await tone(color).tap();
        expect(await tone(color).getAttribute("aria-checked")).toBe("true");
        await dialog.getByRole("textbox", { name: say("project.label.description") }).fill(`Goes on ${color} work`);
        await make.tap();
        await dialog.waitFor({ state: "hidden" });
        await section.getByRole("listitem").filter({ hasText: `tag ${color}` }).waitFor();
      }

      // Each chip stands on its own colour, its words at 4.5:1 or better in the light theme and the dark.
      for (const dark of [false, true]) {
        await page.evaluate((on) => document.documentElement.classList.toggle("dark", on), dark);
        const drawn = await section.getByRole("listitem").evaluateAll((rows) => {
          const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
          const light = (colour: string): number => {
            canvas.clearRect(0, 0, 1, 1);
            canvas.fillStyle = colour;
            canvas.fillRect(0, 0, 1, 1);
            const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].slice(0, 3).map((part) => {
              const share = part / 255;
              return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
            });
            return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
          };
          return rows.map((row) => {
            const chip = row.querySelector("span > span")!;
            const style = getComputedStyle(chip);
            const [low, high] = [light(style.color), light(style.backgroundColor)].sort((a, b) => a - b);
            return { ground: style.backgroundColor, contrast: (high! + 0.05) / (low! + 0.05) };
          });
        });
        expect(new Set(drawn.map((chip) => chip.ground)).size).toBe(colors.length);
        for (const chip of drawn) expect(chip.contrast).toBeGreaterThanOrEqual(4.5);
      }
      await page.evaluate(() => document.documentElement.classList.remove("dark"));
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);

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
      expect(await section.getByRole("listitem").count()).toBe(colors.length - 1);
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

  // The artifacts tab holds the documents the project links, and no other thing it links.
  test(
    "the artifacts tab lists the project's documents alone",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "artifacts");
      const memo = page.getByRole("link", { name: "Launch memo" });
      await memo.waitFor();
      expect(await memo.getAttribute("href")).toBe("/bmo/artifact/a1");
      expect(await page.locator("[data-artifact]").count()).toBe(1);
      expect(await page.getByRole("link", { name: "Spec note" }).count()).toBe(0);
      // A finger's press opens the document under the console's base path.
      await memo.tap();
      await page.waitForURL(/\/bmo\/artifact\/a1$/);
      await page.close();
    },
    TEST_MS
  );

  // The people view's own rest switch (docs/design.md, 「What a project carries」): it stands on the worker's row,
  // says what the seat does while it rests, and a finger's press writes this project's own rest onto that seat alone.
  test(
    "a worker's rest stands on its row, and a press switches it",
    async () => {
      const page = await phone();

      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      const row = page.getByRole("listitem").filter({ hasText: "Shop hand" });

      await row.waitFor();

      const rest = row.getByRole("switch", { name: say("project.action.rest_of").replace("{name}", "Shop hand") });

      // It stands as the service answered it: at rest.
      expect(await rest.getAttribute("aria-checked")).toBe("true");

      // The press writes this project's own rest onto the seat, and the row is read again with the answer.
      await rest.tap();
      await page.waitForFunction(() => document.querySelector("[data-worker-rest]")?.getAttribute("aria-checked") === "false");
      expect(host.rested).toEqual([{ rest: false }]);

      // The row's other key, taking the worker off, stands beside the switch and is reached by its own press, and
      // the switch's own box lies inside the phone's width rather than past its edge.
      expect(await row.getByRole("button", { name: say("project.action.take_off") }).count()).toBe(1);
      const box = await rest.boundingBox();
      const across = await page.evaluate(() => ({
        scroll: (document.scrollingElement as HTMLElement | null)?.scrollWidth ?? 0,
        view: window.innerWidth
      }));

      expect(box).not.toBeNull();
      expect(box!.x + box!.width).toBeLessThanOrEqual(across.view + 0.5);
      expect(across.scroll).toBeLessThanOrEqual(across.view + 0.5);
      await page.close();
    },
    TEST_MS
  );

  // A copy shows the settings this project set apart from the global seat, and its member puts one back by a press.
  test(
    "a copy's own settings stand on its row, and a press puts one back to the global value",
    async () => {
      const page = await phone();

      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      const row = page.getByRole("listitem").filter({ hasText: "Lookout" });

      await row.waitFor();
      expect(await row.getByText(say("project.override.heading")).count()).toBe(1);
      // A worker that sets nothing of its own shows no such line.
      expect(await page.getByRole("listitem").filter({ hasText: "Shop hand" }).getByText(say("project.override.heading")).count()).toBe(0);

      await row.locator("[data-worker-follow]").filter({ hasText: say("project.override.setting.roads") }).tap();
      await page.waitForFunction(() => document.querySelectorAll("[data-worker-follow]").length === 1);
      expect(host.followed).toEqual([{ follow: ["roads"] }]);
      await page.close();
    },
    TEST_MS
  );

  // A project needs no agent declared: the copies of the reader's global seats work it, and each role says whether
  // the reader declared one of their own, which adding an agent or taking it off switches.
  test(
    "each role stands as default or own, a copy is marked default and stays, and adding or taking off an agent switches the role",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      const coder = page.locator('[data-role-line="coder"]');
      const scout = page.locator('[data-role-line="scout"]');
      await coder.getByText(say("project.seats.own"), { exact: true }).waitFor();
      await scout.getByText(say("project.seats.default"), { exact: true }).waitFor();

      const section = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.workers"), exact: true }) });
      const copy = section.getByRole("listitem").filter({ hasText: "Lookout" });
      await copy.getByText(say("project.mark.default"), { exact: true }).waitFor();
      expect(await copy.getByRole("button", { name: say("project.action.take_off") }).count()).toBe(0);
      const declared = section.getByRole("listitem").filter({ hasText: "Shop hand" });
      expect(await declared.getByText(say("project.mark.default"), { exact: true }).count()).toBe(0);
      await section.getByRole("button", { name: say("project.label.role"), exact: true }).tap();
      await page.getByRole("option", { name: /Scout/ }).tap();
      await section.getByRole("button", { name: say("project.placeholder.model"), exact: true }).tap();
      await page.getByRole("option", { name: /opus-x/ }).tap();
      await section.getByRole("button", { name: say("project.action.declare"), exact: true }).tap();
      await scout.getByText(say("project.seats.own"), { exact: true }).waitFor();

      const added = section.getByRole("listitem").filter({ hasText: "scout-new" });
      await added.getByRole("button", { name: say("project.action.take_off") }).tap();
      await added.waitFor({ state: "detached" });
      await scout.getByText(say("project.seats.default"), { exact: true }).waitFor();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
      await page.close();
    },
    TEST_MS
  );

  test(
    "an item stands as its source answered it for the reader",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "items");

      const opening = page.getByRole("link", { name: "Spec note" });
      await opening.waitFor();
      expect(await opening.getAttribute("href")).toBe("/bmo/note/n1");
      expect(await fontSize(opening)).toBe("14px");
      await page.getByRole("link", { name: say("project.action.share") }).waitFor();
      await page.getByText(say("project.item.refused")).waitFor();
      // The linked document is the artifacts tab's, and no row here.
      expect(await page.getByRole("link", { name: "Launch memo" }).count()).toBe(0);
      await page.close();
    },
    TEST_MS
  );

  test(
    "an issue is raised, worked and moved in the goals view, and a project made opens at once",
    async () => {
      const page = await phone();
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
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);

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
      await page.close();
    },
    TEST_MS
  );

  test(
    "a thing is linked by choosing its kind and picking it from what the typed words find",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "items");
      await page.getByRole("button", { name: say("project.action.link") }).first().tap();
      const dialog = page.getByRole("dialog", { name: say("project.title_link") });

      // The kinds stand by their own words, the first chosen; the drive's is pressed and the note's again.
      await dialog.getByRole("radio", { name: say("project.kind.drive.file") }).tap();
      await dialog.getByRole("radio", { name: say("project.kind.note.note") }).tap();
      expect(await dialog.getByRole("radio", { name: say("project.kind.note.note") }).getAttribute("aria-checked")).toBe("true");
      // A document is not a kind to link here.
      expect(await dialog.getByRole("radio", { name: say("project.kind.artifact.artifact") }).count()).toBe(0);

      // The things are searched as the words are typed, and the one pressed is linked.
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
    "a job's role and model are chosen from what the service offers",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "goals");
      await page.getByRole("button", { name: say("project.action.new_job") }).tap();
      const dialog = page.getByRole("dialog", { name: say("project.title_job") });

      const role = dialog.getByRole("button", { name: say("project.label.role"), exact: true });
      const model = dialog.getByRole("button", { name: say("project.label.model"), exact: true });

      // The model's own explanation stands under its control, never between its label and the control, so the two
      // controls set side by side start on one line.
      const said = await settled(dialog.getByText(say("project.hint.model")));
      const control = await settled(model);
      expect(said !== null && control !== null && said.y >= control.y + control.height).toBe(true);

      // A role's name says what the role is, so its list shows no line under the name, and the list stands
      // as wide as the field it drops from.
      await role.tap();
      await page.getByRole("option", { name: /Coder/ }).waitFor();
      expect(await page.getByText("Writes code").count()).toBe(0);
      const roleBox = await settled(role);
      const roleList = await settled(page.locator('[role="listbox"]').locator("xpath=.."));
      expect(roleList !== null && roleBox !== null && roleList.width <= roleBox.width + 1).toBe(true);
      await page.getByRole("option", { name: /Coder/ }).tap();
      expect(await role.textContent()).toContain("Coder");
      await model.tap();
      await page.getByRole("option", { name: /opus-x/ }).tap();
      expect(await model.textContent()).toContain("opus-x");
      await page.close();
    },
    TEST_MS
  );

  test(
    "a service that refuses a search is named, and the picker stands for another kind",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "items");
      await page.getByRole("button", { name: say("project.action.link") }).first().tap();
      const dialog = page.getByRole("dialog", { name: say("project.title_link") });

      // The drive answers and will not search for this reader. The picker says which service it is, in the words
      // that tell a refusal from a silence, and stands open for another kind to be chosen.
      const drive = dialog.getByRole("radio", { name: say("project.kind.drive.file") });
      await drive.tap();
      const refused = say("project.message.source_refused").replace("{service}", say("project.source.drive"));
      await dialog.getByText(refused).waitFor();

      // A kind whose service answers takes the notice away, and its thing is linked as any other.
      await dialog.getByRole("radio", { name: say("project.kind.note.note") }).tap();
      for (let waited = 0; (await dialog.getByText(refused).count()) > 0; waited += 100) {
        if (waited > FOLLOWS_MS) throw new Error("the notice stood over the kinds");
        await page.waitForTimeout(100);
      }
      await dialog.getByRole("button", { name: say("project.label.thing"), exact: true }).tap();
      await page.getByRole("option", { name: "Shop spec" }).tap();
      await dialog.getByRole("button", { name: say("project.action.link"), exact: true }).tap();
      await dialog.waitFor({ state: "hidden" });
      expect(host.linked).toContainEqual(expect.objectContaining({ source: "note", kind: "note", ref: "n1" }));
      await page.close();
    },
    TEST_MS
  );

  test(
    "the people view draws each person by face, name and organisation, and marks its agents",
    async () => {
      const page = await phone();
      const included = { repository: "shop", addedBy: "1", addedAt: 0, resolved: { state: "ok", path: "/review/shop" } };
      await page.route(/\/projects\/p1\/repositories(\?|$)/, (route) => route.fulfill({ json: { items: [included], more: false } }));
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      const repository = page.getByRole("link", { name: "shop", exact: true });
      await repository.waitFor();
      expect(await repository.getAttribute("href")).toBe("/bmo/review/shop");

      // A member stands with a face, the name the console's directory answers in place of the sign-in
      // name, and the organisation they belong to under it.
      const member = page.locator("li", { hasText: "Mel Owner" }).first();
      await member.waitFor();
      expect(await member.locator('[data-slot="fallback"], [data-slot="image"]').count()).toBeGreaterThan(0);
      expect(await member.getByText("Development").count()).toBeGreaterThan(0);
      expect(await fontSize(member.getByText("Mel Owner", { exact: true }))).toBe("14px");
      expect(await fontSize(repository)).toBe("14px");
      expect(await fontSize(page.getByRole("heading", { name: say("project.heading.members"), exact: true }))).toBe("14px");

      // An agent declared for the project is marked as an agent beside its face.
      const worker = page.locator("li", { hasText: "Shop hand" }).first();
      await worker.waitFor();
      expect(await worker.getByText(say("project.mark.agent")).count()).toBe(1);
      expect(await fontSize(worker.getByText("Shop hand", { exact: true }))).toBe("14px");

      // The people list gives each person a face beside the name.
      const peopleField = page.getByRole("button", { name: say("project.placeholder.person") });
      await peopleField.tap();
      const peopleList = page.locator('[data-slot="content"]').last();
      await peopleList.getByText("Bo Builder").waitFor();
      expect(await peopleList.locator('[data-slot="itemLeadingAvatar"]').count()).toBeGreaterThan(0);
      await closeLists(page);

      // A unit's long line is cut at the field's width, which the list never passes.
      const unitField = page.getByRole("button", { name: say("project.placeholder.unit") });
      const fieldBox = await settled(unitField);
      await unitField.tap();
      const unitList = page.locator('[role="listbox"]').last().locator("xpath=..");
      await unitList.getByText("Company · Global commerce platform rebuilding programme, infrastructure and payments division").waitFor();
      const listBox = await settled(unitList);
      expect(listBox !== null && fieldBox !== null && listBox.width <= fieldBox.width + 1).toBe(true);
      await page.close();
    },
    TEST_MS
  );

  test(
    "at a desk a refused last-talked read says why on the pill and opens no project",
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
      await page.close();
    },
    TEST_MS
  );

  test(
    "at a desk the page opens on the project last talked in, the list left of its room and the panel right of it",
    async () => {
      const page = await desk();
      const asked = host.lastTalkedAsked();
      await page.goto(`${host.address}/project`);
      await page.waitForURL(new RegExp(`/project/${FIRST.id}$`));
      expect(host.lastTalkedAsked()).toBeGreaterThan(asked);

      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal");
      const list = (await page.getByRole("navigation", { name: say("project.aria.list") }).boundingBox())!;
      const panel = (await page.locator("[data-project-panel]").boundingBox())!;
      const beside = (await room.boundingBox())!;
      expect(list.x + list.width).toBeLessThanOrEqual(beside.x + 0.5);
      expect(beside.x + beside.width).toBeLessThanOrEqual(panel.x + 0.5);
      expect(await page.getByRole("link", { name: FIRST.name }).getAttribute("aria-current")).toBe("page");
      // The panel stands open, so no key opens it, and the room is no tab of its own.
      expect(await page.getByRole("button", { name: say("project.action.open_panel") }).count()).toBe(0);
      expect(await page.getByRole("tab", { name: say("project.view.chat") }).count()).toBe(0);

      await openView(page, "items");
      await page.getByText("Spec note").waitFor();
      expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0);
      await page.context().close();
    },
    TEST_MS
  );

  test(
    "leaving the project page for another screen stays there",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project`);
      await page.waitForURL(new RegExp(`/project/${FIRST.id}$`));
      await page.locator(`iframe[title="${say("project.view.chat")}"]`).waitFor();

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
    "the list's refresh and add stand on the first group title's row, and on a row of their own with no group",
    async () => {
      for (const [open, path] of [
        [phone, "/project"],
        [desk, `/project/${FIRST.id}`]
      ] as const) {
        const page = await open();
        await page.goto(`${host.address}${path}`);
        const list = page.getByRole("navigation", { name: say("project.aria.list") });
        const buttons = [COMMON.action.refresh, say("project.action.new")].map((name) => list.getByRole("button", { name, exact: true }));
        await list.locator("li").first().waitFor();
        const heading = list.getByRole("heading", { name: say("project.group.own") });
        const title = (await heading.boundingBox())!;
        const row = (await heading.locator("..").boundingBox())!;
        expect(Math.abs(title.y + title.height / 2 - (row.y + row.height / 2))).toBeLessThanOrEqual(1);
        for (const button of buttons) {
          const box = (await button.boundingBox())!;
          expect(Math.abs(box.y + box.height / 2 - (row.y + row.height / 2))).toBeLessThanOrEqual(1);
          expect(box.x).toBeGreaterThanOrEqual(title.x + title.width);
        }

        host.emptyProjects(true);
        try {
          await page.reload();
          await list.getByText(say("project.message.none")).waitFor();
          expect(await list.locator("h2").count()).toBe(0);
          const bare = (await buttons[0].locator("xpath=ancestor::div[2]").boundingBox())!;
          for (const button of buttons) {
            const box = (await button.boundingBox())!;
            expect(Math.abs(box.y + box.height / 2 - (bare.y + bare.height / 2))).toBeLessThanOrEqual(1);
          }
        } finally {
          host.emptyProjects(false);
        }
        await page.context().close();
      }
    },
    TEST_MS
  );

  // The list and the room stand side by side behind one splitter: its handle is the shared hairline between the two,
  // and drawing it to the right widens the list and narrows the room.
  test(
    "the splitter between the list and the room draws the list's width",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      const list = page.getByRole("navigation", { name: say("project.aria.list") });
      await list.locator("li").first().waitFor();
      const handle = page.locator("[data-resize-handle]");
      await handle.waitFor();
      expect(await handle.count()).toBe(1);

      const before = (await settled(list))!;
      const box = (await settled(handle))!;
      const midY = box.y + box.height / 2;
      await page.mouse.move(box.x + box.width / 2, midY);
      await page.mouse.down();
      await page.mouse.move(box.x + box.width / 2 + 120, midY, { steps: 12 });
      await page.mouse.up();

      const after = (await settled(list))!;
      expect(after.width).toBeGreaterThan(before.width + 40);
      await page.close();
    },
    TEST_MS
  );

  // A console that lends its side panel draws the project's tabs there, and the screen draws no panel of its own.
  test(
    "the project's tabs stand in the console's side panel where it lends one",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project/${FIRST.id}?console-panel`);
      const lent = page.locator("[data-console-panel]");
      await lent.getByRole("tab", { name: new RegExp(say("project.view.notices")) }).waitFor();
      expect(await page.locator("[data-project-panel]").count()).toBe(0);
      await lent.getByRole("tab", { name: new RegExp(say("project.view.items")) }).click();
      await lent.getByText("Spec note").waitFor();

      await lent.getByRole("tab", { name: new RegExp(say("project.view.artifacts")) }).click();
      const memo = lent.getByRole("link", { name: "Launch memo" });
      await memo.waitFor();
      expect(await memo.getAttribute("data-opens-side")).toBe("");
      expect(await fontSize(memo)).toBe("14px");

      // Narrowed to a phone's width the tabs stay lent, and the screen draws no panel of its own.
      await page.setViewportSize(PHONE);
      await toldToGo(await roomFrame(page.locator(`iframe[title="${say("project.view.chat")}"]`)), "/rooms/77?embed=1&color=teal&back=1");
      expect(await lent.getByRole("tab").count()).toBe(7);
      expect(await page.locator("[data-project-panel]").count()).toBe(0);
      await page.context().close();
    },
    TEST_MS
  );

  test(
    "under a console on a phone no head stands over the room, and the room's back button returns to the list",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?console-panel`);
      const room = page.locator(`iframe[title="${say("project.view.chat")}"]`);
      await room.waitFor();
      await page.locator("[data-console-panel]").getByRole("tab").first().waitFor();
      expect(await room.getAttribute("src")).toBe("/bmo/rooms/77?embed=1&color=teal&back=1");
      expect(await page.getByLabel(say("project.action.back")).count()).toBe(0);
      expect(await page.locator("[data-panel-open]").count()).toBe(0);

      const frame = (await (await room.elementHandle())!.contentFrame())!;
      await frame.waitForURL(/embed=1&color=teal&back=1$/);
      await frame.evaluate(() => window.parent.postMessage({ kind: "bmo-room-back" }, window.location.origin));
      await page.waitForURL(/\/project$/);
      await page.getByRole("link", { name: FIRST.name }).waitFor();
      await page.context().close();
    },
    TEST_MS
  );

  test(
    "another project of the list stands from its row while it is read, the lent tabs on the one chosen",
    async () => {
      const page = await desk();
      const made = await page.request.post(`${host.address}/proxy/project/projects`, { data: { name: "Second venture" } });
      const second = (await made.json()) as { id: string };
      await page.goto(`${host.address}/project/${FIRST.id}?console-panel`);
      const lent = page.locator("[data-console-panel]");
      const items = lent.getByRole("tab", { name: new RegExp(say("project.view.items")) });
      await items.click();
      await lent.getByText("Spec note").waitFor();
      const tabs = await lent.getByRole("tab").count();

      const release = host.holdProject(second.id);
      const opened = page.waitForResponse((answer) => answer.url().endsWith(`/projects/${second.id}/open`));
      try {
        await page.getByRole("link", { name: "Second venture" }).click();
        await page.waitForURL(new RegExp(`/project/${second.id}`));
        // The second project's view reads its own while the project's read is held, and no outline is drawn.
        await opened;
        await lent.getByText("Spec note").waitFor();
        expect(await lent.locator("[data-project-loading]").count()).toBe(0);
        expect(await lent.getByRole("tab").count()).toBe(tabs);
        expect(await items.getAttribute("aria-selected")).toBe("true");
      } finally {
        release(true);
      }
      // A refused read of a project that stands from its row is said on the pill, the view staying.
      await page.getByText(say("project.code.forbidden")).waitFor();
      await lent.getByText("Spec note").waitFor();

      // A project the list has not yet answered for has no row to stand from: its refused read says so in the tab,
      // which stays, and another project chosen is read as ever.
      const again = host.holdProject(second.id);
      try {
        await page.goto(`${host.address}/project/${second.id}?console-panel`);
        await lent.locator("[data-project-loading]").waitFor();
      } finally {
        again(true);
      }
      await lent.getByText(say("project.message.failed")).waitFor();
      expect(await lent.getByRole("tab").count()).toBe(tabs);
      await page.getByRole("link", { name: FIRST.name }).click();
      await items.click();
      await lent.getByText("Spec note").waitFor();
      expect(await lent.getByText(say("project.message.failed")).count()).toBe(0);
      expect(await lent.locator("[data-project-loading]").count()).toBe(0);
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
    "a dialog asks before a change is thrown away and only then",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project`);
      const create = page.getByRole("button", { name: say("project.action.new") });
      const dialog = page.getByRole("dialog", { name: say("project.title_new") });
      const name = dialog.getByRole("textbox", { name: say("project.label.name") });

      await create.tap();
      await name.waitFor();
      await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });

      await create.tap();
      await name.fill("Draft");
      await name.fill("");
      await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });

      await create.tap();
      await name.fill("Kept");
      await page.keyboard.press("Escape");
      // The question opens over the form as a dialog of its own, the last one standing.
      const dialogs = page.locator('[role="dialog"][data-state="open"]');
      for (let waited = 0; (await dialogs.count()) < 2; waited += 100) {
        if (waited > FOLLOWS_MS) throw new Error("no question was asked");
        await page.waitForTimeout(100);
      }
      await page.keyboard.press("Escape");
      for (let waited = 0; (await dialogs.count()) > 1; waited += 100) {
        if (waited > FOLLOWS_MS) throw new Error("the question stood");
        await page.waitForTimeout(100);
      }
      await name.waitFor();
      expect(await name.inputValue()).toBe("Kept");
      await page.close();
    },
    TEST_MS
  );

  // The goals view (`docs/design.md`, 「Goals」, 「The console surface」) at a phone's width: the list and the body
  // behind one splitter, the list opened over the body by the button carrying the chosen goal's name, the chosen
  // goal kept in the address so the way back returns to it, and the items of no goal at the end of the list.
  test(
    "the goals view opens on a goal, and the goal chosen stands in the address",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals`);

      // The tab opens on the goal standing under way, its head counting its items over the ones that stand. The
      // chosen goal is named by the button that opens the list, and by no title row over its work.
      const chosen = (goal: string) => page.locator("[data-choice-sidebar-open]").filter({ hasText: goal });
      await chosen("Release 1.0").waitFor();
      expect(await page.locator("[data-choice-sidebar-body] h2").count()).toBe(0);
      await page.getByText("1/2 50%").waitFor();
      await listed(page, "101,102");
      expect(await fontSize(titled(checkLine(page, "Ring the bank"), "Ring the bank"))).toBe("14px");
      // The head names the repositories the goal chose, beside the word that says they are its own.
      await page.getByText(say("project.label.goal_repositories"), { exact: true }).waitFor();
      await page.getByText("shop", { exact: true }).waitFor();
      expect(page.url()).toContain("goal=g1");

      // The due day is reached on the goal's own head at a phone's width and opens where it is changed, and the
      // form it opens closes untouched.
      await page.getByRole("button", { name: dueLeft }).tap();
      const editor = page.getByRole("dialog", { name: say("project.action.edit") });
      await editor.waitFor();
      await page.keyboard.press("Escape");
      await editor.waitFor({ state: "hidden" });

      // The done group stands shut until the head of the list opens it, and the list stays open while it does.
      const rows = page.locator("[data-choice-sidebar-list]:visible");
      await page.locator("[data-choice-sidebar-open]").tap();
      await rows.getByText(say("project.goal_state.active")).waitFor();
      expect(await rows.locator('[data-choice-sidebar-row="g2"]').count()).toBe(0);
      await rows.getByRole("button", { name: say("project.action.unfold_done").replace("{n}", "1") }).tap();
      await rows.locator('[data-choice-sidebar-row="g2"]').tap();

      // The goal chosen is one step of the history, so the way back returns to the goal the reader came from.
      await chosen("Legacy shut").waitFor();
      expect(page.url()).toContain("goal=g2");
      await page.goBack();
      await chosen("Release 1.0").waitFor();
      expect(page.url()).toContain("goal=g1");

      // At the end of the list, the items belonging to no goal.
      await page.locator("[data-choice-sidebar-open]").tap();
      await rows.locator('[data-choice-sidebar-row="none"]').tap();
      await chosen(say("project.label.no_goal")).waitFor();
      await listed(page, "104");
      await checkLine(page, "Order boxes").waitFor();
      expect(await checkLine(page, "Ring the bank").count()).toBe(0);
      await page.close();
    },
    TEST_MS
  );

  test(
    "a goal's state is set on the goal, and a goal added from the list's head stands planned",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);

      // Setting the goal done while items still stand says how many stand, beside the act itself.
      await page.getByRole("button", { name: say("project.goal_state.active") }).tap();
      // The count beside the act follows what stands under the goal, which the tests before it moved about.
      await page.getByText(new RegExp(say("project.message.goal_left").replace("{n}", "\\d+"))).waitFor();
      await page.getByRole("menuitem", { name: say("project.goal_state.planned") }).tap();
      await page.getByRole("button", { name: say("project.goal_state.planned") }).waitFor();
      expect(host.states.at(-1)).toEqual({ id: "g1", state: "planned" });

      await page.close();
    },
    TEST_MS
  );

  // At a desk's width the same view stands as two panes behind one edge: the goals on the left with their state and
  // progress, the chosen goal and its work on the right, and the goal added from the head of the list.
  test(
    "at a desk's width the goals stand beside their work, and a goal added from the list starts planned",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);

      const list = page.locator("[data-choice-sidebar-list]");
      await list.getByText("Release 1.0").waitFor();
      await list.getByText("Legacy shut").waitFor({ state: "hidden" });
      const chosen = (goal: string) => list.locator(`[data-choice-sidebar-row="${goal}"][aria-current="page"]`);
      await chosen("g1").waitFor();
      await page.locator("[data-goal-head]").waitFor();

      // The two panes' heads end on one line: the body's row of tabs and search wears the list head's height, so at a desk's
      // width the two borders form one straight line.
      const listHead = await settled(page.locator("[data-choice-sidebar-list] > div").first());
      const bodyHead = await settled(page.locator("[data-choice-sidebar-body] header > div").first());
      expect(listHead !== null && bodyHead !== null && Math.abs(listHead.y + listHead.height - (bodyHead.y + bodyHead.height)) <= 1).toBe(true);
      expect(listHead !== null && bodyHead !== null && Math.abs(listHead.height - 48) <= 1 && Math.abs(bodyHead.height - 48) <= 1).toBe(true);

      // The state, the due day and the keys beside them share the band's centre line. The band's first button is
      // the state and its last the removal, whatever state stands.
      const band = page.locator("[data-goal-head] button");
      const chip = await settled(band.first());
      const edit = await settled(band.nth(2));
      expect(chip !== null && edit !== null && Math.abs(chip.y + chip.height / 2 - (edit.y + edit.height / 2)) <= 1).toBe(true);

      // A count past a thousand carries its separator.
      const due = page.getByRole("button", { name: dueLeft });
      expect((await due.innerText()).includes(",")).toBe(true);

      // The due day leads where it is changed: the goal's own form, which closes untouched and asks nothing.
      await due.click();
      const editor = page.getByRole("dialog", { name: say("project.action.edit") });
      await editor.getByRole("textbox", { name: say("project.label.title") }).waitFor();
      await page.keyboard.press("Escape");
      await editor.waitFor({ state: "hidden" });
      await chosen("g1").waitFor();

      // The shut group opens from the head of the list, and its goal is then chosen by a press.
      await list.getByRole("button", { name: new RegExp(say("project.action.unfold_done").replace("{n}", "\\d+")) }).click();
      await list.locator('[data-choice-sidebar-row="g2"]').click();
      await chosen("g2").waitFor();
      expect(page.url()).toContain("goal=g2");

      // A goal added from the head of the list stands planned, concerning every repository of the project.
      await list.getByRole("button", { name: say("project.action.new_goal") }).click();
      const dialog = page.getByRole("dialog", { name: say("project.action.new_goal") });
      await dialog.getByRole("textbox", { name: say("project.label.title") }).fill("Beta");
      await dialog.getByRole("button", { name: say("project.action.new_goal") }).click();
      await dialog.waitFor({ state: "hidden" });
      expect(host.created.length).toBe(1);
      await chosen((host.created[0] as { id: string }).id).waitFor();
      await page.getByRole("button", { name: say("project.goal_state.planned") }).waitFor();
      await page.getByText(say("project.label.all_repositories")).waitFor();
      expect(page.url()).toContain(`goal=${(host.created[0] as { id: string }).id}`);

      // The list's edge is the shared splitter's own handle, dividing the two panes.
      expect(await page.locator("[data-choice-sidebar] [role='separator']").count()).toBeGreaterThan(0);
      await page.close();
    },
    TEST_MS
  );

  // Both searches of the goals view stand where the list's column and the tabs' row leave them less than a box
  // needs, so each is the layer's search button (`bmo-ux-design-rules`, controls.md 「Search」), never a box
  // squeezed to fit.
  test(
    "at a desk's width each search of the goals view folds to the layer's button",
    async () => {
      const page = await desk();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);
      await page.locator("[data-goal-head]").waitFor();

      const goalsKey = page.getByRole("button", { name: searchNamed(say("project.heading.goals")), exact: true });
      const itemsKey = page.getByRole("button", { name: ITEMS_BUTTON, exact: true });
      await goalsKey.waitFor();
      await itemsKey.waitFor();
      expect(await page.locator("[data-choice-sidebar-list] input").count()).toBe(0);
      expect(await page.getByRole("textbox", { name: SEARCH_BOX, exact: true }).count()).toBe(0);

      // The button is centred on the row's other pieces: the opener, the tabs and it stand on one axis.
      const keyBox = await settled(itemsKey);
      const kindBox = await settled(page.getByRole("tab", { name: say("project.entry.all"), exact: true }));
      expect(keyBox !== null && kindBox !== null && Math.abs(keyBox.y + keyBox.height / 2 - (kindBox.y + kindBox.height / 2)) <= 1).toBe(true);

      // A press drops the field out under the button at a comfortable width, and the focus goes to it.
      await itemsKey.click();
      const field = page.getByRole("textbox", { name: ITEMS_BUTTON, exact: true });
      await field.waitFor();
      expect(await page.evaluate((name) => document.activeElement?.getAttribute("aria-label") === name, ITEMS_BUTTON)).toBe(true);
      const box = await settled(field);
      expect(box !== null && box.width >= 240).toBe(true);

      // The words narrow the goal's jobs, and the button stands marked while they do.
      await field.fill("sign IN");
      await listed(page, "101");
      expect((await itemsKey.getAttribute("class"))?.includes("primary")).toBe(true);

      // Closing the field on Escape keeps the words, and the button still stands marked for them.
      await page.keyboard.press("Escape");
      await field.waitFor({ state: "hidden" });
      expect((await itemsKey.getAttribute("class"))?.includes("primary")).toBe(true);
      await itemsKey.click();
      expect(await page.getByRole("textbox", { name: ITEMS_BUTTON, exact: true }).inputValue()).toBe("sign IN");
      await page.keyboard.press("Escape");

      // The list's own search folds the same way, and its words narrow the goals.
      await goalsKey.click();
      const goalField = page.getByRole("textbox", { name: searchNamed(say("project.heading.goals")), exact: true });
      await goalField.waitFor();
      await goalField.fill("no such goal");
      const empty = page.locator("[data-choice-sidebar-empty]");
      await empty.waitFor();
      expect(await empty.innerText()).toBe(COMMON.status.no_match);
      await page.close();
    },
    TEST_MS
  );

  // The fold is read off the search's own place, never off the screen's kind: given the room a box needs, the same
  // search stands as the full box again.
  test(
    "where the row leaves the items' search a box's room it stands as the full box",
    async () => {
      const page = await desk({ width: 900, height: 900 });
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);
      await page.locator("[data-goal-head]").waitFor();

      expect(await page.getByRole("button", { name: ITEMS_BUTTON, exact: true }).count()).toBe(0);
      const field = page.getByRole("textbox", { name: SEARCH_BOX, exact: true });
      await field.waitFor();
      await field.fill("sign IN");
      await listed(page, "101");
      await page.close();
    },
    TEST_MS
  );

  // The goal's job list, checklist and issues under one row of kind tabs and a search (`docs/design.md`, 「The console
  // surface」), an issue tagged from its own row and a to-do carrying no tag.
  test(
    "the goals view's tabs and search narrow its entries, and a tag put on one stands in its colour",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);
      await checkLine(page, "Ring the bank").waitFor();
      await openView(page, "settings");
      const settings = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.tags"), exact: true }) });
      await settings.getByRole("button", { name: say("project.action.new_tag"), exact: true }).tap();
      const dialog = page.getByRole("dialog", { name: say("project.action.new_tag") });
      await dialog.getByRole("textbox", { name: say("project.label.name") }).fill("hotfix");
      await dialog.getByRole("radio", { name: say("project.color.red"), exact: true }).tap();
      await dialog.getByRole("button", { name: say("project.action.new_tag"), exact: true }).tap();
      await dialog.waitFor({ state: "hidden" });

      // The goals view, kept behind the settings, offers the new tag as it is returned to.
      await openView(page, "goals");
      const entry = (words: string) => page.getByRole("listitem").filter({ hasText: words });
      const kind = (name: string) => page.getByRole("tab", { name: say(`project.entry.${name}`), exact: true });
      // The search shares the row with the tabs, so on a phone it stands as the layer's button: each fill drops the
      // field open, and the field is watched away again, since it floats over the tabs the test turns to next.
      const fillSearch = async (words: string): Promise<void> => {
        await (await itemsField(page)).fill(words);
        await page.keyboard.press("Escape");
      };
      // A tab's panel slides in while the one before slides out, so the rows are read once that one has gone.
      const turn = async (name: string): Promise<void> => {
        await kind(name).tap();
        await page.locator('[class*="bmo-slide-"][class*="-leave-active"]').waitFor({ state: "detached" });
      };
      const jobs = page.locator("[data-console-todo-rows]");
      const todo = checkLine(page, "Ring the bank");
      const newJob = page.getByRole("button", { name: say("project.action.new_job") });

      // The job list is the console's own rows, handed the numbers of the goal's jobs.
      await listed(page, "101,102");
      await jobs.waitFor();
      await todo.waitFor();
      await jobs.evaluate((node) => (node.dataset.kept = "yes"));

      // A change of the project reads the view again where it stands: the tab and the words stand with it.
      await turn("todo");
      await fillSearch("bank");
      await openView(page, "settings");
      const naming = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.naming"), exact: true }) });
      await naming.getByRole("textbox", { name: say("project.label.description") }).fill("Ship it");
      await naming.getByRole("button", { name: COMMON.action.save, exact: true }).tap();
      await page.getByText(say("project.message.saved")).first().waitFor();
      await openView(page, "goals");
      await todo.waitFor();
      expect(await kind("todo").getAttribute("aria-selected")).toBe("true");
      const kept = await (await itemsField(page)).inputValue();
      await page.keyboard.press("Escape");
      expect(kept).toBe("bank");
      await turn("all");
      await fillSearch("");
      await jobs.waitFor();

      // On a phone the search's button stands beside the list's opener, and the tabs on the line under them.
      const opener = await settled(page.locator("[data-choice-sidebar-open]"));
      const key = await settled(page.getByRole("button", { name: ITEMS_BUTTON, exact: true }));
      const tab = await settled(kind("all"));
      expect(opener !== null && key !== null && tab !== null && key.x >= opener.x + opener.width - 1 && tab.y >= key.y + key.height - 1).toBe(true);

      // A job is added at the job list's head, a to-do over the checklist.
      await turn("job");
      await todo.waitFor({ state: "detached" });
      await jobs.waitFor();
      await newJob.waitFor();
      expect(await page.getByRole("button", { name: say("project.action.new_todo") }).count()).toBe(0);
      // Another kind only hides the list, so the console's item window stands for an item an address names.
      await turn("todo");
      await jobs.waitFor({ state: "hidden" });
      expect(await jobs.getAttribute("data-kept")).toBe("yes");
      await todo.waitFor();
      expect(await newJob.count()).toBe(0);
      await turn("issue");
      await todo.waitFor({ state: "detached" });
      await page.getByRole("textbox", { name: say("project.placeholder.issue") }).fill("Card refused");
      await page.getByRole("button", { name: say("project.action.raise"), exact: true }).tap();
      const issue = entry("Card refused");
      await issue.waitFor();
      await turn("all");
      await todo.waitFor();

      // A job by its title whatever its case and by its number with or without its mark, a to-do by its words.
      await fillSearch("sign IN");
      await todo.waitFor({ state: "detached" });
      await listed(page, "101");
      for (const number of ["#102", "102"]) {
        await fillSearch(number);
        await listed(page, "102");
      }
      await fillSearch("BANK");
      await todo.waitFor();
      await fillSearch("no such words");
      await todo.waitFor({ state: "detached" });
      expect(await page.getByText(say("project.message.no_matches")).count()).toBe(3);
      await fillSearch("");

      // An issue takes a tag from its own row, drawn in the tag's colour on a line under the title; a to-do has none.
      expect(await todo.getByRole("button", { name: say("project.action.tags"), exact: true }).count()).toBe(0);
      const option = page.getByRole("option", { name: "hotfix" });
      const toggle = async (row: Locator): Promise<void> => {
        await row.getByRole("button", { name: say("project.action.tags"), exact: true }).tap();
        await option.tap();
        await closeLists(page);
      };
      await toggle(issue);
      const chip = issue.locator(".bg-red-700", { hasText: "hotfix" });
      await chip.waitFor();
      const name = await settled(issue.locator("span.truncate").first());
      const drawn = await settled(chip);
      expect(name !== null && drawn !== null && name.width >= 80 && drawn.y >= name.y + name.height - 1).toBe(true);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
      await fillSearch("hotfix");
      await issue.waitFor();
      await todo.waitFor({ state: "detached" });
      await fillSearch("");
      await toggle(issue);
      await issue.locator(".bg-red-700").waitFor({ state: "detached" });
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

  // At a phone's width the shared row and every menu opened from it are worked as a finger works them: the title
  // keeps room beside the keys, no menu item is cut, and nothing sends the page sideways.
  test(
    "a phone's width keeps a row whole and its menu uncut",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}?tab=goals&goal=g1`);

      const row = checkLine(page, "Ring the bank");
      await row.waitFor();
      const box = await settled(row);
      expect(box !== null && box.width <= PHONE.width + 1).toBe(true);
      const title = await settled(titled(row, "Ring the bank"));
      expect(title !== null && title.width >= 80).toBe(true);

      // A job is added at the head of the job list, a to-do over the checklist.
      await page.getByRole("button", { name: say("project.action.new_job") }).waitFor();
      await page.getByRole("button", { name: say("project.action.new_todo") }).waitFor();

      // The menu an issue's row moves it with shows every goal whole and stays on the screen.
      await page.getByRole("textbox", { name: say("project.placeholder.issue") }).fill("Menu check");
      await page.getByRole("button", { name: say("project.action.raise"), exact: true }).tap();
      await page.getByRole("listitem").filter({ hasText: "Menu check" }).getByRole("button", { name: say("project.action.move_goal") }).tap();
      const menu = page.getByRole("menu");
      await menu.waitFor();
      const menuBox = await settled(menu);
      expect(menuBox !== null && menuBox.x >= -1 && menuBox.x + menuBox.width <= PHONE.width + 1).toBe(true);
      const item = menu.getByRole("menuitem", { name: "Release 1.0" });
      expect(await item.evaluate((node) => node.scrollWidth <= node.clientWidth + 1)).toBe(true);

      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
      await page.close();
    },
    TEST_MS
  );

  // What the overview keeps of the goals is one line that leads to the goals view, and no list of them.
  test(
    "the overview leads to the goals view and holds no list of the goals",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "overview");

      const count = new RegExp(say("project.status.goals_count").replace("{n}", "\\d+").replace("{done}", "\\d+"));
      const line = page.getByRole("button", { name: count });
      await line.waitFor();
      expect(await page.getByText("Release 1.0").count()).toBe(0);

      await line.tap();
      await page.getByRole("tab", { name: say("project.entry.all"), exact: true }).waitFor();
      expect(await page.getByRole("tab", { name: say("project.view.goals") }).getAttribute("aria-selected")).toBe("true");
      expect(page.url()).toContain("goal=");
      await page.close();
    },
    TEST_MS
  );

  // The description and the context are written in markdown: drawn as its elements at a phone's width, edited as
  // the words that were typed.
  test(
    "the overview draws the description and the context as markdown and edits them as typed",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "overview");

      const context = page.locator('section[aria-labelledby="project-context"]');
      await context.getByRole("heading", { level: 2, name: "Scope" }).waitFor();
      expect(await context.locator("li").count()).toBe(2);
      expect(await context.locator("li strong").innerText()).toBe("checkout");
      expect(await context.locator("li code").innerText()).toBe("cart");
      expect(await context.locator("li").first().evaluate((node) => getComputedStyle(node.parentElement!).listStyleType)).toBe("disc");

      const link = context.getByRole("link", { name: "the plan" });
      expect(await link.getAttribute("href")).toBe("https://example.com/plan");
      expect(await link.getAttribute("target")).toBe("_blank");
      expect(await link.getAttribute("rel")).toBe("noopener noreferrer");

      expect(await context.locator("script, img").count()).toBe(0);
      expect(await context.locator('a[href^="javascript:"]').count()).toBe(0);
      expect(await page.evaluate(() => "attacked" in window)).toBe(false);
      await page.locator("strong", { hasText: /^shop$/ }).waitFor();

      // What is wider than the phone scrolls in its own box, and sends nothing around it sideways.
      for (const wide of [context.locator("pre"), context.locator("table")]) {
        expect(await wide.evaluate((node) => node.scrollWidth > node.clientWidth && node.getBoundingClientRect().right <= window.innerWidth)).toBe(true);
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);

      await context.getByRole("button", { name: say("project.action.edit") }).tap();
      expect(await context.getByRole("textbox").inputValue()).toBe(CONTEXT);
      await page.close();
    },
    TEST_MS
  );

  // The supervisors of the project's room (docs/design.md, 「The console surface」), at a phone's width: the section
  // stands above the agents, a supervisor picked from the list of every one comes in under its owner's name, and its
  // row's own key takes it out. Each control is reached by scrolling and pressed where nothing stands over it.
  test(
    "the room's supervisors stand above the agents, one is brought in from the list and taken out on its row",
    async () => {
      const context = await withRoom(await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }));
      const page = await context.newPage();
      page.setDefaultTimeout(FOLLOWS_MS);

      // A control pressed as a finger presses it: scrolled into view, and the element drawn at its centre is the
      // control itself or inside it, so no other element stands over the press.
      const press = async (control: Locator): Promise<void> => {
        await control.scrollIntoViewIfNeeded();
        const box = await settled(control);
        expect(box).not.toBeNull();
        const atCentre = await control.evaluate((element, [x, y]) => {
          const hit = document.elementFromPoint(x!, y!);
          return hit !== null && (element === hit || element.contains(hit));
        }, [box!.x + box!.width / 2, box!.y + box!.height / 2]);
        expect(atCentre).toBe(true);
        await control.tap();
      };

      await page.goto(`${host.address}/project/${FIRST.id}`);
      await openView(page, "people");

      const heading = page.getByRole("heading", { name: say("project.heading.supervisors"), exact: true });
      const agents = page.getByRole("heading", { name: say("project.heading.workers"), exact: true });
      await heading.waitFor();
      const top = (of: Locator) => of.evaluate((element) => element.getBoundingClientRect().top);
      expect(await top(heading)).toBeLessThan(await top(agents));

      const section = page.locator("section", { has: heading });
      await section.getByRole("listitem").filter({ hasText: "Mel's helper" }).waitFor();

      await press(section.getByRole("button", { name: say("project.placeholder.supervisor") }));
      const option = page.getByRole("option", { name: /Team helper/ });
      await option.waitFor();
      // The supervisor already in the room is not offered again; every other one is, whoever's it is.
      expect(await page.getByRole("option", { name: /Mel's helper/ }).count()).toBe(0);
      expect(await page.getByRole("option", { name: /Bo's helper/ }).count()).toBe(1);
      await option.tap();
      await press(section.getByRole("button", { name: say("project.action.bring_supervisor"), exact: true }));

      const brought = section.getByRole("listitem").filter({ hasText: "Team helper" });
      await brought.waitFor();
      expect(await brought.getByText("Development").count()).toBe(1);
      expect(host.supervisorCalls).toEqual([{ brought: "team10" }]);

      await press(brought.getByRole("button", { name: say("project.action.take_out") }));
      await brought.waitFor({ state: "detached" });
      expect(host.supervisorCalls).toEqual([{ brought: "team10" }, { takenOut: "team10" }]);

      // The settings carry no room section of their own any more.
      await openView(page, "settings");
      await page.getByRole("heading", { name: say("project.heading.keeping"), exact: true }).waitFor();
      expect(await page.locator("#project-room").count()).toBe(0);
      await context.close();
    },
    TEST_MS
  );

  // The people view as it is laid out at a desk's width and at a phone's: nothing scrolls the page sideways, the
  // supervisors' list stretches across its row with its add at the right end, a supervisor's name and owner stand
  // whole, a list holding nothing says so in one line centred under its heading, and at a desk the row's take-out
  // key answers a hover with a colour of its own and its name in a tooltip.
  for (const [width, open] of [["desk", desk], ["phone", phone]] as const) {
    test(
      `the people view holds its rows and its add at a ${width}'s width`,
      async () => {
        const page = await open();
        // The room's supervisors are held back until the skeleton standing for them has been measured.
        let release = (): void => {};
        const held = new Promise<void>((resolve) => (release = resolve));
        await page.route(/\/room\/supervisors$/, async (route) => {
          if (route.request().method() === "GET") await held;
          await route.continue();
        });
        await page.goto(`${host.address}/project/${FIRST.id}`);
        await openView(page, "people");

        const heading = page.getByRole("heading", { name: say("project.heading.supervisors"), exact: true });
        const section = page.locator("section", { has: heading });
        const waiting = section.getByRole("status");
        await waiting.waitFor();
        const standIn = (await waiting.boundingBox())!.height;
        release();
        const row = section.getByRole("listitem").filter({ hasText: "Mel's helper" });
        await row.waitFor();
        expect(await waiting.count()).toBe(0);
        // The skeleton stood exactly as tall as the row that took its place.
        expect(standIn).toBe((await row.boundingBox())!.height);

        const sideways = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        expect(sideways).toBe(0);

        const field = (await section.locator("form > div").first().boundingBox())!;
        const add = (await section.getByRole("button", { name: say("project.action.bring_supervisor"), exact: true }).boundingBox())!;
        const whole = (await section.boundingBox())!;
        expect(add.y).toBe(field.y);
        expect(field.x).toBe(whole.x);
        expect(Math.round(add.x + add.width)).toBe(Math.round(whole.x + whole.width));
        expect(add.x - (field.x + field.width)).toBe(8);

        const cut = await row.locator(".truncate").evaluateAll((lines) => lines.filter((line) => line.scrollWidth > line.clientWidth).length);
        expect(cut).toBe(0);

        const units = page.locator("section", { has: page.getByRole("heading", { name: say("project.heading.units"), exact: true }) });
        const empty = units.getByText(say("project.message.no_units"), { exact: true });
        await empty.waitFor();
        const centred = await empty.evaluate((line) => {
          const text = document.createRange();
          text.selectNodeContents(line);
          const words = text.getBoundingClientRect();
          const list = line.getBoundingClientRect();
          return Math.abs(words.left + words.width / 2 - (list.left + list.width / 2));
        });
        expect(centred).toBeLessThan(1);

        if (width === "desk") {
          const key = row.getByRole("button", { name: say("project.action.take_out") });
          const colour = () => key.evaluate((element) => getComputedStyle(element).backgroundColor);
          const rest = await colour();
          await key.hover();
          await page.getByRole("tooltip", { name: say("project.action.take_out") }).waitFor();
          expect(await colour()).not.toBe(rest);
        }
        await page.context().close();
      },
      TEST_MS
    );
  }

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
        await section("presets").getByText("own-preset", { exact: true }).waitFor();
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
        await dialog.getByRole("textbox", { name: say("project.label.brief_job") }).fill("All of it.");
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
        expect(await section("presets").getByRole("button", { name: say("project.action.delete"), exact: true }).count()).toBe(0);
        expect(await chosen.isDisabled()).toBe(true);

        host.stopPipelines(true);
        await settings();
        await pipelines.getByText(say("project.message.owned_failed"), { exact: true }).waitFor();

        FIRST.offers = { pipelines: false, presets: true };
        await settings();
        expect(await pipelines.count()).toBe(0);
      } finally {
        FIRST.access = "owner";
        FIRST.offers = { pipelines: true, presets: true };
        host.stopPipelines(false);
        await page.context().close();
      }
    },
    TEST_MS
  );
});
