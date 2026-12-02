// The dev host speaks to its screens with the bundle's own words and the few of the layer's `common.*` words the
// screens draw, which a console answers from its own pack: vue-i18n stood up by hand, the bundle's pack read from
// its i18n folder. The console's common words stand in packs of this host's own, so a browser check reads real
// words while every code file of the repository stays in English.

import { createI18n } from "vue-i18n";

import commonEn from "../../i18n/common.en.json";
import commonKo from "../../i18n/common.ko.json";
import en from "../../../i18n/en.json";
import ko from "../../../i18n/ko.json";

export default defineNuxtPlugin({
  name: "project-dev-i18n",
  enforce: "pre",
  setup(nuxtApp) {
    nuxtApp.vueApp.use(
      createI18n({ legacy: false, globalInjection: true, locale: "ko", fallbackLocale: "en", messages: { en: { ...en, common: commonEn }, ko: { ...ko, common: commonKo } } })
    );
  }
});
