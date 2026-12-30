// The dev host speaks to its screens with the bundle's own words and the few of the layer's `common.*` words the
// screens draw, which a console answers from its own pack: vue-i18n stood up by hand, the bundle's pack read from
// its i18n folder. The console's common words stand in packs of this host's own, so a browser check reads real
// words while every code file of the repository stays in English.
// A cookie names the language the host speaks.

import { createI18n } from "vue-i18n";

import commonEn from "../../i18n/common.en.json";
import commonJa from "../../i18n/common.ja.json";
import commonKo from "../../i18n/common.ko.json";
import commonZhCN from "../../i18n/common.zh-CN.json";
import en from "../../../i18n/en.json";
import ja from "../../../i18n/ja.json";
import ko from "../../../i18n/ko.json";
import zhCN from "../../../i18n/zh-CN.json";

/** The cookie a browser names the dev host's language by, Korean where none is set. */
const LOCALE_COOKIE = "bmo-dev-locale";

/** The locale the layer reads figures and moments in, by the language the cookie names. */
const FIGURES: Record<string, string> = { ko: "ko-KR", en: "en-US", ja: "ja-JP", "zh-CN": "zh-CN" };

export default defineNuxtPlugin({
  name: "project-dev-i18n",
  enforce: "pre",
  setup(nuxtApp) {
    const messages = {
      en: { ...en, common: commonEn },
      ko: { ...ko, common: commonKo },
      ja: { ...ja, common: commonJa },
      "zh-CN": { ...zhCN, common: commonZhCN }
    };
    const asked = useCookie<string | null>(LOCALE_COOKIE).value ?? "ko";

    if (!Object.hasOwn(messages, asked)) throw createError({ statusCode: 400, statusMessage: `the dev host has no language pack for ${asked}`, fatal: true });

    updateAppConfig({ bmoUi: { locale: FIGURES[asked] } });
    nuxtApp.vueApp.use(createI18n({ legacy: false, globalInjection: true, locale: asked, fallbackLocale: false, messages }));
  }
});
