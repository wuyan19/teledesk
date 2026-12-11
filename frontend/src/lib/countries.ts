// 国家/地区与电话区号数据。
//
// 区号与号码解析交给 `libphonenumber-js`（与业界主流登录表单一致），
// 中文地区名用 `Intl.DisplayNames` 生成，避免维护一份上千行的静态表。

import {
  getCountries,
  getCountryCallingCode,
  isSupportedCountry,
} from "libphonenumber-js";
import type { CountryCode } from "libphonenumber-js";

/** 一个国家/地区的展示信息。 */
export interface Country {
  /** ISO 3166-1 alpha-2，例如 `CN`。 */
  iso: CountryCode;
  /** 国际区号，不含 `+`，例如 `86`。 */
  dial: string;
  /** 中文地区名，例如「中国」。 */
  name: string;
}

/** 默认地区：中国大陆。 */
export const DEFAULT_COUNTRY: CountryCode = "CN";

/** 上次选择保存在本机的键名。 */
const STORAGE_KEY = "teledesk.phoneCountry";

/** 下拉列表里置顶的常用地区。 */
const PINNED: CountryCode[] = [
  "CN",
  "HK",
  "MO",
  "TW",
  "US",
  "GB",
  "JP",
  "KR",
  "SG",
  "MY",
  "AU",
  "CA",
];

const regionNames = (() => {
  try {
    return new Intl.DisplayNames(["zh-CN"], { type: "region" });
  } catch {
    return null;
  }
})();

function regionName(iso: string): string {
  try {
    return regionNames?.of(iso) ?? iso;
  } catch {
    return iso;
  }
}

function toCountry(iso: CountryCode): Country {
  return { iso, dial: getCountryCallingCode(iso), name: regionName(iso) };
}

/** 全部地区：常用地区置顶，其余按中文名排序。 */
export const countries: Country[] = (() => {
  const pinned = PINNED.filter((iso) => isSupportedCountry(iso)).map(toCountry);
  const pinnedSet = new Set(pinned.map((item) => item.iso));
  const rest = getCountries()
    .filter((iso) => !pinnedSet.has(iso))
    .map(toCountry)
    .sort((left, right) => left.name.localeCompare(right.name, "zh-Hans-CN"));
  return [...pinned, ...rest];
})();

const byIso = new Map<string, Country>(countries.map((item) => [item.iso, item]));

/** 按 ISO 码取地区信息；未知码回退到默认地区。 */
export function findCountry(iso: CountryCode): Country {
  return byIso.get(iso) ?? byIso.get(DEFAULT_COUNTRY) ?? toCountry(DEFAULT_COUNTRY);
}

/** 按名称、ISO 码或区号过滤地区。 */
export function searchCountries(query: string): Country[] {
  const keyword = query.trim().toLowerCase().replace(/^\+/, "");
  if (!keyword) {
    return countries;
  }
  return countries.filter((item) => {
    return (
      item.name.toLowerCase().includes(keyword) ||
      item.iso.toLowerCase().includes(keyword) ||
      item.dial.startsWith(keyword)
    );
  });
}

/** 读取上次选择的地区；没有记录或已不受支持时回退到默认地区。 */
export function storedCountry(): CountryCode {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved && isSupportedCountry(saved)) {
      return saved as CountryCode;
    }
  } catch {
    // 隐私模式或禁用存储时忽略，使用默认地区。
  }
  return DEFAULT_COUNTRY;
}

/** 记住本次选择的地区。 */
export function rememberCountry(iso: CountryCode): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, iso);
  } catch {
    // 存不下不影响登录流程。
  }
}
