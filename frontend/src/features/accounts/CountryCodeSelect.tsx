import { Check, ChevronDown, Search } from "lucide-react";
import type { CountryCode } from "libphonenumber-js";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { findCountry, rememberCountry, searchCountries } from "../../lib/countries";
import { cn } from "../../lib/utils";

interface CountryCodeSelectProps {
  value: CountryCode;
  onChange: (iso: CountryCode) => void;
  disabled?: boolean;
}

interface MenuPosition {
  left: number;
  top: number;
  width: number;
  above: boolean;
  listMaxHeight: number;
}

/**
 * 国际区号选择器：按钮 + 可搜索下拉，选中后把选择记在本机。
 *
 * 只负责区号本身，号码的拼接与校验由调用方用 `libphonenumber-js` 完成。
 * 下拉层渲染到 body，避免被登录对话框的滚动容器裁切。
 */
export function CountryCodeSelect({
  value,
  onChange,
  disabled,
}: CountryCodeSelectProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [menu, setMenu] = useState<MenuPosition | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const listId = useId();

  const current = findCountry(value);
  const results = useMemo(() => searchCountries(query), [query]);
  const activeResult = results[active];

  const updatePosition = () => {
    const trigger = triggerRef.current;
    if (!trigger) {
      return;
    }
    const rect = trigger.getBoundingClientRect();
    const width = Math.min(288, Math.max(200, window.innerWidth - 16));
    const left = Math.min(
      Math.max(8, rect.left),
      Math.max(8, window.innerWidth - width - 8),
    );
    const spaceBelow = window.innerHeight - rect.bottom - 8;
    const spaceAbove = rect.top - 8;
    const above = spaceBelow < 260 && spaceAbove > spaceBelow;
    const available = above ? spaceAbove : spaceBelow;
    setMenu({
      left,
      top: above ? rect.top - 4 : rect.bottom + 4,
      width,
      above,
      listMaxHeight: Math.max(120, Math.min(288, available - 44)),
    });
  };

  useEffect(() => {
    if (!open) {
      return;
    }
    setQuery("");
    setActive(0);
    updatePosition();
    searchRef.current?.focus();

    const handlePointerDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (
        !rootRef.current?.contains(target) &&
        !menuRef.current?.contains(target)
      ) {
        setOpen(false);
      }
    };
    const handleViewportChange = () => updatePosition();
    const handleEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      // 捕获阶段处理，关闭地区列表时不触发外层登录对话框的 Esc 关闭。
      event.preventDefault();
      event.stopPropagation();
      close();
    };
    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleEscape, true);
    window.addEventListener("resize", handleViewportChange);
    window.addEventListener("scroll", handleViewportChange, true);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleEscape, true);
      window.removeEventListener("resize", handleViewportChange);
      window.removeEventListener("scroll", handleViewportChange, true);
    };
  }, [open]);

  useEffect(() => {
    setActive(0);
  }, [query]);

  useEffect(() => {
    if (!open || !activeResult) {
      return;
    }
    document
      .getElementById(`${listId}-${activeResult.iso}`)
      ?.scrollIntoView({ block: "nearest" });
  }, [activeResult, listId, open]);

  const choose = (iso: CountryCode) => {
    onChange(iso);
    rememberCountry(iso);
    setOpen(false);
    window.setTimeout(() => triggerRef.current?.focus(), 0);
  };

  const close = () => {
    setOpen(false);
    window.setTimeout(() => triggerRef.current?.focus(), 0);
  };

  const toggle = () => {
    if (open) {
      setOpen(false);
      return;
    }
    updatePosition();
    setOpen(true);
  };

  const handleSearchKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape") {
      // 阻止 Esc 冒泡到外层对话框，避免只关闭下拉时连登录窗口一起关掉。
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    if (event.key === "Tab") {
      setOpen(false);
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((index) => Math.min(index + 1, Math.max(results.length - 1, 0)));
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((index) => Math.max(index - 1, 0));
      return;
    }
    if (event.key === "Home") {
      event.preventDefault();
      setActive(0);
      return;
    }
    if (event.key === "End") {
      event.preventDefault();
      setActive(Math.max(results.length - 1, 0));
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
        ref={triggerRef}
        type="button"
        onClick={toggle}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={`国际区号，当前 ${current.name} +${current.dial}`}
        className={cn(
          "flex h-10 items-center gap-1.5 rounded-control border border-border bg-surface-secondary px-2.5 font-mono text-[13px] text-ink transition-colors",
          "focus-visible:outline-primary disabled:cursor-not-allowed disabled:opacity-45",
          open ? "border-primary" : "hover:border-border-strong",
        )}
      >
        <span className="tracking-[0.02em]">+{current.dial}</span>
        <ChevronDown
          className={cn(
            "h-3.5 w-3.5 text-secondary transition-transform",
            open ? "rotate-180" : null,
          )}
          aria-hidden="true"
        />
      </button>

      {open && menu
        ? createPortal(
            <div
              ref={menuRef}
              className="fixed z-[55] overflow-hidden rounded-panel border border-border bg-surface shadow-popover"
              style={{
                left: menu.left,
                top: menu.top,
                width: menu.width,
                transform: menu.above ? "translateY(-100%)" : undefined,
              }}
            >
              <div className="flex items-center gap-2 border-b border-border px-3 py-2">
                <Search
                  className="h-3.5 w-3.5 shrink-0 text-secondary"
                  strokeWidth={1.75}
                  aria-hidden="true"
                />
                <input
                  ref={searchRef}
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  onKeyDown={handleSearchKeyDown}
                  placeholder="搜索国家/地区或区号"
                  aria-label="搜索国家或地区"
                  role="combobox"
                  aria-expanded={open}
                  aria-autocomplete="list"
                  aria-controls={listId}
                  aria-activedescendant={
                    activeResult ? `${listId}-${activeResult.iso}` : undefined
                  }
                  autoComplete="off"
                  className="h-7 w-full bg-transparent text-[13px] text-ink placeholder:text-muted"
                />
              </div>

              <ul
                id={listId}
                role="listbox"
                aria-label="国家/地区"
                className="overflow-y-auto py-1"
                style={{ maxHeight: menu.listMaxHeight }}
              >
                {results.map((country, index) => (
                  <li key={country.iso}>
                    <button
                      id={`${listId}-${country.iso}`}
                      type="button"
                      role="option"
                      aria-selected={country.iso === value}
                      onClick={() => choose(country.iso)}
                      onMouseEnter={() => setActive(index)}
                      className={cn(
                        "flex w-full items-center justify-between gap-3 px-3 py-2 text-left text-[13px] transition-colors",
                        index === active ? "bg-surface-hover" : null,
                        country.iso === value
                          ? "font-medium text-primary"
                          : "text-ink",
                      )}
                    >
                      <span className="min-w-0 truncate">
                        {country.name}
                        <span className="ml-1.5 font-mono text-[11px] font-normal text-secondary">
                          {country.iso}
                        </span>
                      </span>
                      <span className="flex shrink-0 items-center gap-1.5">
                        {country.iso === value ? (
                          <Check
                            className="h-3.5 w-3.5 text-primary"
                            strokeWidth={2}
                            aria-hidden="true"
                          />
                        ) : null}
                        <span className="font-mono text-[12px] text-secondary">
                          +{country.dial}
                        </span>
                      </span>
                    </button>
                  </li>
                ))}

                {results.length === 0 ? (
                  <li className="px-3 py-2 text-[13px] text-secondary">
                    没有匹配的地区
                  </li>
                ) : null}
              </ul>
            </div>,
            document.body,
          )
        : null}
    </div>
  );
}
