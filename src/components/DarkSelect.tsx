import { useEffect, useRef, useState } from "react";

export interface DarkSelectOption {
  value: string;
  label: string;
  disabled?: boolean;
}

interface DarkSelectProps {
  value: string;
  options: DarkSelectOption[];
  onChange: (value: string) => void;
  disabled?: boolean;
  className?: string;
  menuClassName?: string;
  placeholder?: string;
  ariaLabel?: string;
}

/**
 * Custom dark dropdown component that renders identically on Linux (WebKitGTK/KDE)
 * and Windows (WebView2), avoiding GTK's white-background native <select> bug.
 */
export function DarkSelect({
  value,
  options,
  onChange,
  disabled = false,
  className = "",
  menuClassName = "",
  placeholder = "",
  ariaLabel,
}: DarkSelectProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  const selected = options.find((opt) => opt.value === value);

  useEffect(() => {
    if (!open) return;
    const handlePointerDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const handleToggle = () => {
    if (disabled) return;
    setOpen((prev) => !prev);
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const enabled = options.filter((o) => !o.disabled);
      if (enabled.length === 0) return;
      const curIdx = enabled.findIndex((o) => o.value === value);
      const nextIdx =
        e.key === "ArrowDown"
          ? curIdx < 0
            ? 0
            : (curIdx + 1) % enabled.length
          : curIdx < 0
            ? enabled.length - 1
            : (curIdx - 1 + enabled.length) % enabled.length;
      onChange(enabled[nextIdx].value);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      setOpen((prev) => !prev);
    }
  };

  return (
    <div ref={rootRef} className="relative w-full">
      <button
        type="button"
        role="combobox"
        aria-expanded={open}
        aria-label={ariaLabel}
        disabled={disabled}
        onClick={handleToggle}
        onKeyDown={handleKeyDown}
        className={`flex w-full items-center justify-between gap-2 text-left transition outline-none ${
          disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"
        } ${className}`}
      >
        <span className="truncate text-zinc-100">
          {selected ? selected.label : placeholder || value}
        </span>
        <svg
          className={`h-4 w-4 shrink-0 text-zinc-400 transition-transform duration-150 ${
            open ? "rotate-180 text-cyan-300" : ""
          }`}
          viewBox="0 0 20 20"
          fill="currentColor"
          aria-hidden="true"
        >
          <path
            fillRule="evenodd"
            d="M5.23 7.21a.75.75 0 011.06.02L10 11.168l3.71-3.938a.75.75 0 111.08 1.04l-4.25 4.5a.75.75 0 01-1.08 0l-4.25-4.5a.75.75 0 01.02-1.06z"
            clipRule="evenodd"
          />
        </svg>
      </button>

      {open && !disabled && (
        <div
          role="listbox"
          className={`absolute left-0 right-0 z-50 mt-1.5 max-h-60 overflow-y-auto rounded-xl border border-zinc-700/90 bg-[#14141a] p-1 shadow-2xl shadow-black/70 ${menuClassName}`}
        >
          {options.map((opt) => {
            const isSelected = opt.value === value;
            return (
              <button
                key={opt.value}
                type="button"
                role="option"
                aria-selected={isSelected}
                disabled={opt.disabled}
                onClick={() => {
                  if (opt.disabled) return;
                  onChange(opt.value);
                  setOpen(false);
                }}
                className={`flex w-full items-center justify-between gap-2 rounded-lg px-3 py-2 text-left text-xs sm:text-sm transition ${
                  isSelected
                    ? "bg-cyan-500/20 font-semibold text-cyan-200"
                    : "text-zinc-200 hover:bg-zinc-800/90 hover:text-white"
                } ${opt.disabled ? "cursor-not-allowed opacity-45" : "cursor-pointer"}`}
              >
                <span className="truncate">{opt.label}</span>
                {isSelected && (
                  <span className="shrink-0 text-xs text-cyan-300">✓</span>
                )}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
