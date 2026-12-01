// The dev host speaks to its screens with the bundle's own words and the few of the layer's `common.*` words the
// screens draw, which a console answers from its own pack: vue-i18n stood up by hand, the bundle's pack read from
// its i18n folder. The common words here stand only in this host, for a browser check to read real words.

import { createI18n } from "vue-i18n";

import en from "../../../i18n/en.json";
import ko from "../../../i18n/ko.json";

const COMMON = {
  ko: {
    label: { seconds: "{n}초", minutes: "{m}분", hours: "{h}시간", days: "{d}일", hours_minutes: "{h}시간 {m}분", days_hours: "{d}일 {h}시간", minutes_seconds: "{m}분 {s}초", properties: "속성" },
    action: { refresh: "새로고침", cancel: "취소", save: "저장", discard: "버리기", close: "닫기", more: "더보기", previous_month: "이전 달", next_month: "다음 달", previous_year: "이전 연도", next_year: "다음 연도", previous_years: "이전 연도 범위", next_years: "다음 연도 범위" },
    aria: { search_named: "{name} 검색", column_width: "{name} 너비", close_named: "{name} 닫기", increase: "증가", decrease: "감소" },
    title: { discard_changes: "저장하지 않은 변경을 버릴까요?" },
    status: { loading: "불러오는 중…", no_match: "찾은 항목 없음", no_choices: "항목 없음" },
    placeholder: { search: "검색" },
    error: { choices_find_failed: "검색하지 못했습니다" }
  },
  en: {
    label: { seconds: "{n}s", minutes: "{m}m", hours: "{h}h", days: "{d}d", hours_minutes: "{h}h {m}m", days_hours: "{d}d {h}h", minutes_seconds: "{m}m {s}s", properties: "Properties" },
    action: { refresh: "Refresh", cancel: "Cancel", save: "Save", discard: "Discard", close: "Close", more: "More", previous_month: "Previous month", next_month: "Next month", previous_year: "Previous year", next_year: "Next year", previous_years: "Earlier years", next_years: "Later years" },
    aria: { search_named: "Search {name}", column_width: "{name} width", close_named: "Close {name}", increase: "Increase", decrease: "Decrease" },
    title: { discard_changes: "Discard unsaved changes?" },
    status: { loading: "Loading…", no_match: "Nothing found", no_choices: "No choices" },
    placeholder: { search: "Search" },
    error: { choices_find_failed: "Search failed" }
  }
};

export default defineNuxtPlugin({
  name: "project-dev-i18n",
  enforce: "pre",
  setup(nuxtApp) {
    nuxtApp.vueApp.use(
      createI18n({ legacy: false, globalInjection: true, locale: "ko", fallbackLocale: "en", messages: { en: { ...en, common: COMMON.en }, ko: { ...ko, common: COMMON.ko } } })
    );
  }
});
