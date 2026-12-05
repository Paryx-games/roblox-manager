import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { Icon } from "./Icon";
import { useOverlayDismiss } from "../hooks/useOverlayDismiss";

const menuMargin = 8;
const menuGap = 4;

type SelectOption = {
  value: string;
  label: string;
  disabled?: boolean;
  /** Colour token for a small static dot before the label. */
  dot?: string;
};

type SelectProps = {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  ariaLabel: string;
  disabled?: boolean;
  animated?: boolean;
  sizing?: "fill" | "content";
};

export default function Select({
  value,
  options,
  onChange,
  ariaLabel,
  disabled = false,
  animated = true,
  sizing = "fill",
}: SelectProps) {
  const listboxId = useId();
  const rootRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const animationFrameRef = useRef<number | null>(null);
  const [isMenuMounted, setIsMenuMounted] = useState(false);
  const [isOpen, setIsOpen] = useState(false);
  const [highlightedIndex, setHighlightedIndex] = useState(() =>
    Math.max(0, options.findIndex((option) => option.value === value)),
  );
  const shouldAnimate =
    animated && !window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const selectedOption =
    options.find((option) => option.value === value) ?? options[0];

  useOverlayDismiss(rootRef, closeMenu, isOpen);

  function closeMenu() {
    if (animationFrameRef.current !== null) {
      window.cancelAnimationFrame(animationFrameRef.current);
      animationFrameRef.current = null;
    }
    setIsOpen(false);
    if (!shouldAnimate) setIsMenuMounted(false);
  }

  function openMenu() {
    if (disabled) return;
    setHighlightedIndex(
      Math.max(0, options.findIndex((option) => option.value === value)),
    );
    setIsMenuMounted(true);
    if (!shouldAnimate) {
      setIsOpen(true);
      return;
    }
    animationFrameRef.current = window.requestAnimationFrame(() => {
      animationFrameRef.current = null;
      setIsOpen(true);
    });
  }

  function selectOption(option: SelectOption) {
    if (option.disabled) return;
    onChange(option.value);
    closeMenu();
  }

  function moveHighlight(direction: 1 | -1) {
    if (options.length === 0) return;
    let nextIndex = highlightedIndex;
    do {
      nextIndex = (nextIndex + direction + options.length) % options.length;
    } while (options[nextIndex]?.disabled && nextIndex !== highlightedIndex);
    setHighlightedIndex(nextIndex);
  }

  function onTriggerKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (event.key === "Escape" && isOpen) {
      event.preventDefault();
      closeMenu();
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!isOpen) {
        openMenu();
      } else {
        moveHighlight(event.key === "ArrowDown" ? 1 : -1);
      }
      return;
    }
    if ((event.key === "Enter" || event.key === " ") && isOpen) {
      event.preventDefault();
      const option = options[highlightedIndex];
      if (option) selectOption(option);
    }
  }

  // a popover escapes scrolling and collapsing containers, but must be placed by hand
  useLayoutEffect(() => {
    const menu = menuRef.current;
    const root = rootRef.current;
    if (!isMenuMounted || !menu || !root) return;
    menu.showPopover?.();
    const place = () => {
      const anchor = root.getBoundingClientRect();
      const height = menu.offsetHeight;
      const below = window.innerHeight - anchor.bottom - menuMargin;
      const above = below < height && anchor.top > below;
      menu.dataset.side = above ? "above" : "below";
      menu.style.width = `${anchor.width}px`;
      menu.style.left = `${anchor.left}px`;
      menu.style.top = `${above ? Math.max(menuMargin, anchor.top - height - menuGap) : anchor.bottom + menuGap}px`;
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [isMenuMounted, options.length]);

  useEffect(() => {
    if (!isMenuMounted) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) closeMenu();
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [isMenuMounted, shouldAnimate]);

  useEffect(
    () => () => {
      if (animationFrameRef.current !== null) {
        window.cancelAnimationFrame(animationFrameRef.current);
      }
    },
    [],
  );

  return (
    <div
      ref={rootRef}
      className="rm-select"
      data-animated={shouldAnimate ? "true" : "false"}
      data-sizing={sizing}
      data-rm-overlay={isOpen ? "" : undefined}
    >
      {sizing === "content" && (
        <div className="rm-select-width" aria-hidden="true">
          {options.map((option) => (
            <span key={option.value}>{option.label}</span>
          ))}
        </div>
      )}
      <button
        className="rm-select-trigger"
        type="button"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={isOpen}
        aria-controls={listboxId}
        aria-activedescendant={
          isOpen ? `${listboxId}-option-${highlightedIndex}` : undefined
        }
        disabled={disabled}
        onClick={() => (isOpen ? closeMenu() : openMenu())}
        onBlur={closeMenu}
        onKeyDown={onTriggerKeyDown}
      >
        <span>
          {selectedOption?.dot && <span className="rm-select-dot" style={{ background: selectedOption.dot }} aria-hidden="true" />}
          {selectedOption?.label ?? "Select an option"}
        </span>
        <Icon name="chevron-down" />
      </button>
      {isMenuMounted && (
        <div
          id={listboxId}
          ref={menuRef}
          popover="manual"
          className={`rm-select-menu ${isOpen ? "is-open" : "is-closed"}`}
          role="listbox"
          aria-label={ariaLabel}
          onTransitionEnd={(event) => {
            if (event.target === event.currentTarget && !isOpen) {
              setIsMenuMounted(false);
            }
          }}
        >
          {options.map((option, index) => (
            <button
              id={`${listboxId}-option-${index}`}
              className={`rm-select-option ${
                option.value === value ? "is-selected" : ""
              } ${index === highlightedIndex ? "is-highlighted" : ""}`}
              key={option.value}
              type="button"
              role="option"
              aria-selected={option.value === value}
              disabled={option.disabled}
              tabIndex={-1}
              onPointerDown={(event) => event.preventDefault()}
              onPointerEnter={() => setHighlightedIndex(index)}
              onClick={() => selectOption(option)}
            >
              {option.dot && <span className="rm-select-dot" style={{ background: option.dot }} aria-hidden="true" />}
              {option.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
