import { ChevronDown, Search } from "lucide-react";
import type { CountryCode } from "libphonenumber-js";
import type { KeyboardEvent } from "react";
import { useEffect, useMemo, useRef, useState } from "react";

import { findCountry, rememberCountry, searchCountries } from "../../lib/countries";
import { cn } from "../../lib/utils";

interface CountryCodeSelectProps {
  value: CountryCode;
  onChange: (iso: CountryCode) => void;
  disabled?: boolean;
}

/**
 * 国际区号选择器：按钮 + 可搜索下拉，选中后把选择记在本机。
 *
 * 只负责区号本身，号码的拼接与校验由调用方用 `libphonenumber-js` 完成。
 */
export function CountryCodeSelect({ value, onChange, disabled }: CountryCodeSelectProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const rootRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);

  const current = findCountry(value);
  const results = useMemo(() => searchCountries(query), [query]);

  useEffect(() => {
    if (!open) {
      return;
    }
    setQuery("");
    setActive(0);
    searchRef.current?.focus();

    const handlePointerDown = (event: MouseEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", handlePointerDown);
    return () => document.removeEventListener("mousedown", handlePointerDown);
  }, [open]);

  useEffect(() => {
    setActive(0);
  }, [query]);

  const choose = (iso: CountryCode) => {
    onChange(iso);
    rememberCountry(iso);
    setOpen(false);
  };

  const handleSearchKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((index) => Math.min(index + 1, results.length - 1));
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((index) => Math.max(index - 1, 0));
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const picked = results[active];
      if (picked) {
        choose(picked.iso);
      }
    }
  };

  return (
    <div ref={rootRef} className="relative">
      <button
        type="button"
        onClick={() => setOpen((previous) => !previous)}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={`国际区号，当前 ${current.name} +${current.dial}`}
        className={cn(
          "flex h-10 items-center gap-1.5 rounded-md border border-line bg-paper px-2.5 font-mono text-[13px] text-ink transition-colors",
          "focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-signal",
          "disabled:cursor-not-allowed disabled:opacity-45",
          open ? "border-petrol" : "hover:border-petrol/50",
        )}
      >
        <span className="tracking-[0.02em]">+{current.dial}</span>
        <ChevronDown
          className={cn(
            "h-3.5 w-3.5 text-muted transition-transform",
            open ? "rotate-180" : null,
          )}
        />
      </button>

      {open ? (
        <div className="absolute left-0 top-full z-20 mt-1 w-72 overflow-hidden rounded-lg border border-line bg-surface shadow-2xl">
          <div className="flex items-center gap-2 border-b border-line px-3 py-2">
            <Search className="h-3.5 w-3.5 shrink-0 text-muted" strokeWidth={2} />
            <input
              ref={searchRef}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={handleSearchKeyDown}
              placeholder="搜索国家/地区或区号"
              aria-label="搜索国家或地区"
              className="h-6 w-full bg-transparent text-[12px] text-ink outline-none placeholder:text-muted/60"
            />
          </div>

          <ul role="listbox" aria-label="国家/地区" className="max-h-64 overflow-y-auto py-1">
            {results.map((country, index) => (
              <li key={country.iso}>
                <button
                  type="button"
                  role="option"
                  aria-selected={country.iso === value}
                  onClick={() => choose(country.iso)}
                  onMouseEnter={() => setActive(index)}
                  className={cn(
                    "flex w-full items-center justify-between gap-3 px-3 py-1.5 text-left text-[12px] transition-colors",
                    index === active ? "bg-paper" : null,
                    country.iso === value ? "text-petrol" : "text-ink",
                  )}
                >
                  <span className="truncate">
                    {country.name}
                    <span className="ml-1.5 font-mono text-[10px] text-muted">
                      {country.iso}
                    </span>
                  </span>
                  <span className="shrink-0 font-mono text-[11px] text-muted">
                    +{country.dial}
                  </span>
                </button>
              </li>
            ))}

            {results.length === 0 ? (
              <li className="px-3 py-2 text-[12px] text-muted">没有匹配的地区</li>
            ) : null}
          </ul>
        </div>
      ) : null}
    </div>
  );
}
