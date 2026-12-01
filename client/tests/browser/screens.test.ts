import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { existsSync } from "node:fs";

import { chromium } from "playwright-core";

import { stoodUp } from "./host";
import { KO, word } from "../words";
import { FIRST } from "./stand-in";

import type { Browser, Page } from "playwright-core";
import type { Host } from "./host";

// The project screens worked by hand at a phone's width (`docs/design.md`, 「The console surface」), over the dev host
// relaying to a stand-in of the service: the list opens a project; a project made from the list's create key opens at
// once; the views' row scrolls sideways and each view is reached by pressing it; an item stands as its source answered
// it, its title opening it and one the reader may not open saying so; and an issue raised stands in the list. A press
// is made as a finger makes it, so a press on something another element stands over fails. A dialog closes at once
// untouched or changed back to what it opened with, and asks before a change is thrown away, the change kept where
// the question is turned down. Skipped where the browser build is not on the machine.

const ready = existsSync(chromium.executablePath());

const HOST_MS = 900_000;
const TEST_MS = 120_000;
const FOLLOWS_MS = 30_000;
const PHONE = { width: 360, height: 780 };

const say = (key: string): string => word(KO, key) as string;

let host: Host;
let browser: Browser;

async function phone(): Promise<Page> {
  const context = await browser.newContext({ viewport: PHONE, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  page.setDefaultTimeout(FOLLOWS_MS);
  return page;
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
    "the list opens a project and its views are each reached by a press",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project`);

      await page.getByRole("link", { name: FIRST.name }).tap();
      await page.getByText("We build a shop.").waitFor();

      for (const view of ["items", "issues", "todos", "people", "settings", "overview"]) {
        const tab = page.getByRole("tab", { name: say(`project.view.${view}`) });
        await tab.scrollIntoViewIfNeeded();
        await tab.tap();
        expect(await tab.getAttribute("aria-selected")).toBe("true");
      }
      await page.close();
    },
    TEST_MS
  );

  test(
    "an item stands as its source answered it for the reader",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await page.getByRole("tab", { name: say("project.view.items") }).tap();

      const opening = page.getByRole("link", { name: "Spec note" });
      await opening.waitFor();
      expect(await opening.getAttribute("href")).toBe("/note/n1");
      await page.getByRole("link", { name: say("project.action.share") }).waitFor();
      await page.getByText(say("project.item.refused")).waitFor();
      await page.close();
    },
    TEST_MS
  );

  test(
    "an issue raised stands in the list, and a project made opens at once",
    async () => {
      const page = await phone();
      await page.goto(`${host.address}/project/${FIRST.id}`);
      await page.getByRole("tab", { name: say("project.view.issues") }).tap();
      await page.getByRole("textbox", { name: say("project.placeholder.issue") }).fill("Checkout breaks");
      await page.getByRole("button", { name: say("project.action.raise") }).tap();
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
});
