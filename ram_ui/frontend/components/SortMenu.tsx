import { ActionMenu } from "./ActionMenu";
import { Icon } from "./Icon";

type SortMenuProps<Value extends string> = {
  label: string;
  value: Value;
  options: { value: Value; label: string }[];
  descending: boolean;
  onChange: (value: Value) => void;
  onDescendingChange: (descending: boolean) => void;
};

/** The one Sort button of a list toolbar, laid out like the Accounts sort menu. */
export function SortMenu<Value extends string>({ label, value, options, descending, onChange, onDescendingChange }: SortMenuProps<Value>) {
  const current = options.find((option) => option.value === value)?.label ?? "";
  const direction = descending ? "Descending" : "Ascending";
  return (
    <ActionMenu
      label={label}
      side="below-start"
      tip={`Sorted by ${current}, ${direction.toLowerCase()}`}
      triggerClassName="account-button sort-menu-button"
      triggerContent={<><Icon name="arrow-up-down" />Sort</>}
      items={[
        {
          label: "Sort by",
          icon: "list-filter",
          detail: current,
          children: options.map((option) => ({ label: option.label, radio: true, checked: value === option.value, onSelect: () => onChange(option.value) })),
        },
        {
          label: "Order",
          icon: descending ? "arrow-down-wide-narrow" : "arrow-up-narrow-wide",
          detail: direction,
          children: [
            { label: "Ascending", icon: "arrow-up-narrow-wide", radio: true, checked: !descending, onSelect: () => onDescendingChange(false) },
            { label: "Descending", icon: "arrow-down-wide-narrow", radio: true, checked: descending, onSelect: () => onDescendingChange(true) },
          ],
        },
      ]}
    />
  );
}
